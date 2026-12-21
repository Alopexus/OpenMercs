package com.openmercs.review.gl1;

import android.app.Activity;
import android.app.Dialog;
import android.graphics.Color;
import android.graphics.drawable.ColorDrawable;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.text.Editable;
import android.text.InputFilter;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

// The phone's own keyboard for one of the game's text fields (ADR 0316).
//
// The game's window is a NativeActivity's, which has no input connection,
// so the keyboard cannot type into it. This shows a small window of its own
// (a Dialog docked at the top, the game drawing on below it) with one
// EditText, and raises the keyboard for it. Every change, and how it ended,
// waits in an inbox the native client drains each frame; the client calls in
// (open, take, close) on its own thread, and nothing here calls the client.
// The window is the UI thread's alone. No text is ever logged.
final class TextEntry {
    // The client takes the inbox every frame while an entry is up. If it
    // stops (its screen ended under the entry), the entry puts itself away.
    private static final long WATCHDOG_MS=3000;
    private static final int PANEL=0xf20c0d10, AMBER=0xfff2b233, INK=0xff07080a;

    private final Activity activity;
    private final TextEntryRules.Inbox inbox=new TextEntryRules.Inbox();
    private final Handler ui=new Handler(Looper.getMainLooper());
    private volatile long taken=SystemClock.uptimeMillis();
    // The UI thread's alone.
    private Dialog dialog;
    private EditText edit;
    private int serial, action;
    private boolean ended, gameWindowSet;

    TextEntry(Activity activity) { this.activity=activity; }

    // ---- The client's calls, on its own thread.

    boolean open(final int serial, final String label, final String text, final int kind,
                 final int action, final int limit) {
        taken=SystemClock.uptimeMillis();
        return ui.post(()->show(serial,label,text,kind,action,limit));
    }

    String[] take() {
        taken=SystemClock.uptimeMillis();
        return inbox.drain();
    }

    void close(final int serial) {
        ui.post(()->{ if (dialog!=null && this.serial==serial) end(TextEntryRules.DISMISSED); });
    }

    // ---- The activity's, on the UI thread: paused or destroyed, the entry
    // goes, its text handed back as a dismissal.

    void pause() {
        if (dialog!=null) end(TextEntryRules.DISMISSED);
    }

    // ---- The UI thread's.

    private void show(int serial, String label, String text, int kind, int action, int limit) {
        if (dialog!=null) end(TextEntryRules.DISMISSED);
        this.serial=serial;
        this.action=action;
        ended=false;
        try {
            if (activity.isFinishing() || activity.isDestroyed()) throw new IllegalStateException("finishing");
            keepGameWindow();
            build(label,text,kind,action,limit);
            dialog.show();
            barsHidden(dialog.getWindow());
            watch(serial);
        } catch (RuntimeException failed) {
            // No window (a BadTokenException), no keyboard service: the
            // client opens the game's own keys on the field instead.
            ended=true;
            Dialog d=dialog;
            dialog=null;
            edit=null;
            if (d!=null) try { d.dismiss(); } catch (RuntimeException ignored) {}
            inbox.post(serial,TextEntryRules.FAILED,"");
        }
    }

    // The game's own window is never resized for the keyboard (NativeActivity
    // asks for that on Android 10 and earlier): the keyboard covers it.
    private void keepGameWindow() {
        if (gameWindowSet) return;
        gameWindowSet=true;
        activity.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING);
    }

    private int dp(int n) {
        return Math.round(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP,n,
            activity.getResources().getDisplayMetrics()));
    }

    private void build(String label, String text, int kind, final int action, int limit) {
        final Dialog d=new Dialog(activity,android.R.style.Theme_Material_Dialog_NoActionBar);
        d.requestWindowFeature(Window.FEATURE_NO_TITLE);
        LinearLayout row=new LinearLayout(activity);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(dp(16),dp(8),dp(12),dp(8));
        row.setBackgroundColor(PANEL);

        TextView name=new TextView(activity);
        name.setText(label==null?"":label);
        name.setTextColor(AMBER);
        name.setTextSize(TypedValue.COMPLEX_UNIT_SP,13);
        name.setLetterSpacing(.08f);
        name.setSingleLine(true);
        name.setEllipsize(TextUtils.TruncateAt.END);
        name.setMaxWidth(dp(220));
        name.setPadding(0,0,dp(12),0);
        row.addView(name,new LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));

        final EditText field=new EditText(activity) {
            // Back ends the entry at once (the text kept), rather than only
            // lowering the keyboard and leaving the entry up.
            @Override public boolean onKeyPreIme(int code, KeyEvent event) {
                if (code==KeyEvent.KEYCODE_BACK) {
                    if (event.getAction()==KeyEvent.ACTION_UP) end(TextEntryRules.DISMISSED);
                    return true;
                }
                return super.onKeyPreIme(code,event);
            }
        };
        field.setSingleLine(true);
        field.setInputType(TextEntryRules.inputType(kind));
        field.setImeOptions(TextEntryRules.imeOptions(kind,action));
        if (limit>0) field.setFilters(new InputFilter[]{new InputFilter.LengthFilter(limit)});
        // The activity theme can supply a white EditText background.
        // Own both colours, including when the IME selects a suggestion.
        field.setBackgroundColor(TextEntryRules.FIELD_BACKGROUND);
        field.setTextColor(TextEntryRules.FIELD_TEXT);
        field.setHighlightColor(0xff654819);
        field.setPadding(dp(12),dp(6),dp(12),dp(6));
        field.setMinHeight(dp(48));
        field.setTextSize(TypedValue.COMPLEX_UNIT_SP,18);
        field.setText(text==null?"":text);
        field.setSelection(field.length());
        field.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) {}
            @Override public void afterTextChanged(Editable s) {
                if (!ended && edit==field) inbox.post(TextEntry.this.serial,TextEntryRules.CHANGED,s.toString());
            }
        });
        field.setOnEditorActionListener((view,id,event)->{
            if (TextEntryRules.pressed(id,event!=null,event!=null && event.getAction()==KeyEvent.ACTION_DOWN)
                    && edit==field) lastKey();
            return true;
        });
        row.addView(field,new LinearLayout.LayoutParams(0,LinearLayout.LayoutParams.WRAP_CONTENT,1));

        Button key=new Button(activity);
        key.setText(TextEntryRules.label(action));
        key.setAllCaps(false);
        key.setTextColor(INK);
        key.setBackgroundColor(AMBER);
        key.setMinWidth(dp(96));
        key.setMinHeight(dp(48));
        key.setOnClickListener(view->{ if (edit==field) lastKey(); });
        LinearLayout.LayoutParams keyAt=new LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        keyAt.leftMargin=dp(12);
        row.addView(key,keyAt);

        d.setContentView(row);
        d.setCancelable(true);
        d.setCanceledOnTouchOutside(true);
        d.setOnCancelListener(x->{ if (dialog==d) end(TextEntryRules.DISMISSED); });
        d.setOnDismissListener(x->{ if (dialog==d) end(TextEntryRules.DISMISSED); });
        d.setOnShowListener(x->{
            field.requestFocus();
            InputMethodManager keyboard=(InputMethodManager)activity.getSystemService(Activity.INPUT_METHOD_SERVICE);
            if (keyboard!=null) keyboard.showSoftInput(field,0);
        });
        Window window=d.getWindow();
        if (window!=null) {
            window.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
            window.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND);
            window.setLayout(WindowManager.LayoutParams.MATCH_PARENT,WindowManager.LayoutParams.WRAP_CONTENT);
            window.setGravity(Gravity.TOP);
            window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE
                |WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING);
        }
        dialog=d;
        edit=field;
    }

    // The field's last key: NEXT and DONE end the entry with the text; SEND
    // hands the line over and empties the entry for the next, as the chat
    // field itself is emptied when it sends.
    private void lastKey() {
        if (dialog==null || ended) return;
        if (action==TextEntryRules.SEND) {
            inbox.post(serial,TextEntryRules.SEND_KEY,edit.getText().toString());
            edit.setText("");
        } else {
            end(TextEntryRules.how(action));
        }
    }

    // The entry ends once: its text handed over with how it ended, then put away.
    private void end(String how) {
        if (dialog==null || ended) return;
        ended=true;
        inbox.post(serial,how,edit==null?"":edit.getText().toString());
        Dialog d=dialog;
        dialog=null;
        edit=null;
        try { d.dismiss(); } catch (RuntimeException ignored) {}
    }

    private void watch(final int serial) {
        ui.postDelayed(new Runnable() {
            @Override public void run() {
                if (dialog==null || ended || TextEntry.this.serial!=serial) return;
                if (SystemClock.uptimeMillis()-taken>WATCHDOG_MS) { end(TextEntryRules.DISMISSED); return; }
                ui.postDelayed(this,500);
            }
        },500);
    }

    // The system bars stay hidden while the entry has the focus, as the
    // game hides them (android.rs's hide_system_bars).
    private static void barsHidden(Window window) {
        if (window==null) return;
        if (Build.VERSION.SDK_INT>=30) {
            WindowInsetsController controller=window.getInsetsController();
            if (controller!=null) {
                controller.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                controller.hide(WindowInsets.Type.systemBars());
            }
        } else {
            window.getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                |View.SYSTEM_UI_FLAG_HIDE_NAVIGATION|View.SYSTEM_UI_FLAG_FULLSCREEN
                |View.SYSTEM_UI_FLAG_LAYOUT_STABLE|View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                |View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }
}
