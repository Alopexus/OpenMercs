package com.openmercs.review.gl1;

import android.app.*;
import android.content.*;
import android.content.res.Configuration;
import android.graphics.*;
import android.graphics.drawable.*;
import android.net.Uri;
import android.os.*;
import android.provider.Settings;
import android.view.*;
import android.widget.*;
import java.io.*;
import java.nio.file.*;
import java.util.Locale;

public final class Launcher extends Activity {
    private static final String[] PAGES = {"Home","Display","Soundtrack","Controllers",
        "Game files","ADDONS","Report a problem","About","Updates"};
    private static final int ORIGINAL=10, TRACKS=12, PACK=14, PLAY=20;
    private static final int AMBER=0xfff2b233, INK=0xff07080a, WHITE=0xffede6d8;
    private SharedPreferences prefs;
    private int page;
    private boolean wide, busy, playing, installing;
    private static final java.util.concurrent.atomic.AtomicBoolean WRITER =
        new java.util.concurrent.atomic.AtomicBoolean();
    private volatile boolean cancel;
    private TextView status;
    private String notice="";
    private Release offered;
    private long lastProgress;
    private static native String validate(String path, boolean music);

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        prefs = getSharedPreferences("launcher", MODE_PRIVATE);
        loadArt();
        page=LauncherLayout.initialPage(!get("original").isEmpty(),prefs.getBoolean("importing",false));
        if (state != null) {
            page = state.getInt("page");
            playing = state.getBoolean("playing");
            notice=state.getString("notice","");
        }
        String pending = get("pending"+Config.CODE);
        if (!pending.isEmpty()) {
            SharedPreferences.Editor edit = prefs.edit().remove("pending"+Config.CODE);
            if (compatibleData(pending)) {
                edit.putString("previous",get("bundle")).putString("bundle",pending);
                notice = "Update installed. Previous data retained.";
            } else {
                notice = "Select the signed release folder for this build in Updates.";
            }
            edit.apply();
        }
        if (!get("started").isEmpty() && !playing) notice = "Last game closed unexpectedly. See Report a problem.";
        if (prefs.getBoolean("importing",false)) notice = "Import interrupted. Choose the source again.";
        render();
    }

    @Override protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        out.putInt("page", page);
        out.putBoolean("playing", playing);
        if (!busy) out.putString("notice",notice);
    }

    @Override public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        render();
    }

    @Override public void onWindowFocusChanged(boolean focus) {
        super.onWindowFocusChanged(focus);
        if (focus) getWindow().getDecorView().setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN |
            View.SYSTEM_UI_FLAG_HIDE_NAVIGATION);
    }

    @Override public void onBackPressed() {
        if (busy) { if (!installing) cancelWork(); return; }
        if (page!=0) go(0); else super.onBackPressed();
    }

    @Override public boolean onKeyDown(int key, KeyEvent e) {
        if (key==KeyEvent.KEYCODE_BUTTON_B || key==KeyEvent.KEYCODE_ESCAPE) {
            if (e.getRepeatCount()==0) onBackPressed();
            return true;
        }
        return super.onKeyDown(key,e);
    }

    private int dp(int n) { return Math.round(n*getResources().getDisplayMetrics().density); }
    private String get(String key) { return prefs.getString(key,""); }
    private boolean compatibleData(String path) {
        return RuntimeData.current(getFilesDir(),path,Config.VERSION,Config.CODE,Config.BUILD);
    }
    private boolean exists(String key) { return !get(key).isEmpty() && new File(get(key)).exists(); }
    private void go(int next) { page=next; notice=""; render(); }

    private LauncherLayout layout;
    private Bitmap scene, logo;
    private Typeface regular, bold, semi, mono;
    private int sideLeft, sideRight;
    private static final int RAISED=0xff0c0d10, PANEL=0xff14161a, MUTED=0xffc9c0b0,
        GOOD=0xff8fd16a, BAD=0xffff4b3a, BRIGHT=0xffffd26b, LINE=0x26ffffff;
    private static final int FILL=-1, WRAP=-2;

    private Bitmap image(String asset) {
        try (InputStream in=getAssets().open(asset)) {
            return BitmapFactory.decodeStream(in);
        } catch (IOException unavailable) { return null; }
    }

    private Typeface face(String asset, Typeface fallback) {
        try { return Typeface.createFromAsset(getAssets(),asset); }
        catch (RuntimeException unavailable) { return fallback; }
    }

    private void loadArt() {
        scene=image("Menu_Background.png");
        logo=image("OpenMercs_Wordmark_1200.png");
        regular=face("Barlow-Regular.ttf",Typeface.DEFAULT);
        bold=face("BarlowCondensed-Bold.ttf",Typeface.DEFAULT_BOLD);
        semi=face("BarlowCondensed-SemiBold.ttf",bold);
        mono=face("IBMPlexMono-Regular.ttf",Typeface.MONOSPACE);
    }

    private LinearLayout stack(LinearLayout parent, boolean horizontal) {
        LinearLayout child=new LinearLayout(this);
        child.setOrientation(horizontal?LinearLayout.HORIZONTAL:LinearLayout.VERTICAL);
        if (parent!=null) parent.addView(child,new LinearLayout.LayoutParams(FILL,WRAP));
        return child;
    }

    private LinearLayout panel(LinearLayout parent,int width,int bg) {
        ScrollView scroll=new ScrollView(this);
        scroll.setBackgroundColor(bg);
        parent.addView(scroll,new LinearLayout.LayoutParams(dp(width),FILL,width==0?1:0));
        LinearLayout inner=stack(null,false);
        scroll.addView(inner,new ScrollView.LayoutParams(FILL,WRAP));
        return inner;
    }

    private LinearLayout inset(LinearLayout parent,int top) {
        LinearLayout child=stack(parent,false);
        int pad=dp(layout.padding);
        child.setPadding(pad,dp(top),pad,dp(16));
        return child;
    }

    private TextView line(LinearLayout parent,String label,int size,int color) {
        TextView t=new TextView(this);
        t.setTypeface(size>=16?bold:size==12?mono:regular);
        t.setTextSize(size);
        t.setTextColor(color);
        t.setText(label);
        t.setIncludeFontPadding(false);
        if (size>=16) t.setLetterSpacing(.04f);
        t.setPadding(0,dp(6),0,dp(6));
        parent.addView(t,new LinearLayout.LayoutParams(FILL,WRAP));
        return t;
    }

    private GradientDrawable fill(int color,int border,int stroke) {
        GradientDrawable d=new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(dp(4));
        if (stroke!=0) d.setStroke(dp(stroke),border);
        return d;
    }

    private void action(View v,int base,int edge,Runnable click) {
        StateListDrawable states=new StateListDrawable();
        states.addState(new int[]{android.R.attr.state_pressed},fill(base==AMBER?0xffb07a22:0xff343539,BRIGHT,1));
        states.addState(new int[]{android.R.attr.state_focused},fill(base,BRIGHT,2));
        states.addState(new int[]{},fill(base,edge,1));
        v.setBackground(states);
        v.setFocusable(true);
        v.setOnClickListener(ignored->click.run());
    }

    private Button button(LinearLayout parent,String label,boolean primary,Runnable click) {
        Button b=new Button(this);
        b.setText(label.toUpperCase(Locale.ROOT));
        b.setAllCaps(false);
        b.setMinHeight(dp(primary?LauncherLayout.PLAY:LauncherLayout.TOUCH));
        b.setMinWidth(0);
        b.setGravity(Gravity.CENTER);
        b.setTextSize(primary?18:16);
        b.setLetterSpacing(.08f);
        b.setTypeface(bold);
        b.setTextColor(primary?INK:WHITE);
        action(b,primary?AMBER:PANEL,primary?AMBER:LINE,click);
        b.setPadding(dp(12),dp(6),dp(12),dp(6));
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(FILL,WRAP);
        lp.bottomMargin=dp(8);
        parent.addView(b,lp);
        if (primary) b.requestFocus();
        return b;
    }

    private void wordmark(LinearLayout parent,int width,boolean home) {
        LinearLayout frame=stack(parent,false);
        frame.setGravity(Gravity.CENTER_VERTICAL);
        frame.setMinimumHeight(dp(home?64:48));
        if (home) action(frame,RAISED,0,()->go(0));
        frame.setPadding(dp(layout.padding),0,dp(layout.padding),0);
        if (logo==null) { line(frame,"OPENMERCS",22,WHITE); return; }
        ImageView image=new ImageView(this);
        image.setImageBitmap(logo);
        image.setContentDescription(home?"OpenMercs Home":"OpenMercs");
        image.setScaleType(ImageView.ScaleType.FIT_START);
        image.setAdjustViewBounds(true);
        LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(dp(width*108/100),WRAP);
        lp.leftMargin=-dp(width/24);
        frame.addView(image,lp);
    }

    private void nav(LinearLayout rail) {
        wordmark(rail,152,true);
        for (int i=1;i<PAGES.length;i++) {
            int dest=i;
            TextView item=line(rail,PAGES[i].toUpperCase(Locale.ROOT),16,WHITE);
            item.setTypeface(i==page?bold:semi);
            item.setGravity(Gravity.CENTER_VERTICAL);
            item.setMinHeight(dp(LauncherLayout.TOUCH));
            action(item,i==page?PANEL:RAISED,0,()->go(dest));
            item.setPadding(dp(24),dp(5),dp(12),dp(5));
            item.setSelected(i==page);
            if (i==page) {
                GradientDrawable marker=fill(AMBER,0,0);
                marker.setBounds(0,0,dp(2),dp(28));
                item.setCompoundDrawables(marker,null,null,null);
                item.setCompoundDrawablePadding(dp(22));
                item.setPadding(0,dp(5),dp(12),dp(5));
            }
        }
        line(rail,Config.VERSION+"\n"+Config.BUILD,12,MUTED).setPadding(dp(24),dp(14),0,dp(16));
    }

    private void banner(LinearLayout p,String text,int color) {
        TextView t=line(p,text,14,WHITE);
        t.setBackground(fill(color==BAD?0xff1c0e0e:color==GOOD?0xff111710:0xff19150d,color,1));
        t.setPadding(dp(14),dp(12),dp(14),dp(12));
        t.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        ((LinearLayout.LayoutParams)t.getLayoutParams()).bottomMargin=dp(8);
        status=t;
    }

    private void showStatus(LinearLayout p) {
        if (notice.isEmpty()) return;
        boolean error=notice.startsWith("Stopped")||notice.contains("interrupted")||notice.contains("unexpectedly")
            || notice.contains("MW2.PRJ")||notice.contains("storage full")||notice.contains("unavailable");
        banner(p,notice,error?BAD:notice.startsWith("Validated")?GOOD:AMBER);
        if (page==0 && error) button(p,"Report a problem",false,()->go(6));
    }

    private void art(LinearLayout parent) {
        FrameLayout band=new FrameLayout(this);
        parent.addView(band,new LinearLayout.LayoutParams(FILL,dp(layout.hero)));
        final boolean landscape=wide;
        View field=new View(this) {
            private final Paint paint=new Paint(Paint.FILTER_BITMAP_FLAG);
            private final Matrix crop=new Matrix();
            private Shader shades;
            @Override protected void onSizeChanged(int w,int h,int oldW,int oldH) {
                if (scene==null || w<=0 || h<=0) return;
                float scale=Math.max((float)w/scene.getWidth(),(float)h/scene.getHeight());
                crop.setScale(scale,scale);
                crop.postTranslate((w-scene.getWidth()*scale)*.70f,(h-scene.getHeight()*scale)*.26f);
                Shader bottom=new LinearGradient(0,h*.52f,0,h,0x0007080a,INK,Shader.TileMode.CLAMP);
                Shader side=new LinearGradient(0,0,w*.75f,0,0xee07080a,0x0007080a,Shader.TileMode.CLAMP);
                shades=landscape?new ComposeShader(bottom,side,PorterDuff.Mode.SRC_OVER):bottom;
            }
            @Override protected void onDraw(Canvas canvas) {
                if (scene==null) return;
                paint.setShader(null);
                canvas.drawBitmap(scene,crop,paint);
                paint.setShader(shades);
                canvas.drawRect(0,0,getWidth(),getHeight(),paint);
            }
        };
        band.addView(field,new FrameLayout.LayoutParams(FILL,FILL));
        if (!wide) {
            LinearLayout brand=stack(null,false);
            band.addView(brand,new FrameLayout.LayoutParams(FILL,WRAP));
            wordmark(brand,Math.min(layout.content,260),false);
        }
        if (layout.split) {
            LinearLayout row=stack(null,true);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setPadding(dp(24),0,dp(24),dp(8));
            band.addView(row,new FrameLayout.LayoutParams(FILL,WRAP,Gravity.BOTTOM));
            playRow(row);
        }
    }

    private void playRow(LinearLayout p) {
        boolean ready=exists("original");
        Button start=button(p,ready?"Play":"Find it",true,()->{
            if (exists("original")) play(); else go(4);
        });
        if (layout.split) {
            LinearLayout.LayoutParams lp=(LinearLayout.LayoutParams)start.getLayoutParams();
            lp.width=dp(layout.playWidth);
            lp.rightMargin=dp(20);
        }
        String quality=get("quality");
        String label=quality.isEmpty()?"Game settings":quality.toUpperCase(Locale.ROOT)+" quality";
        line(p,ready?label+"  ·  "+(exists("tracks")?"Original tracks available":
            compatibleData(get("bundle"))?"Remade soundtrack":"No soundtrack installed"):
            "Bring your own copy of Mercenaries.",14,WHITE);
    }

    private void resume(LinearLayout p) {
        if (exists("stagedMedia")) button(p,"Resume validation of copied files",false,()->work(()->{
            File root=new File(get("stagedMedia"));
            return activate(root,prefs.getBoolean("stagedMusic",false));
        }));
    }

    private void home(LinearLayout parent) {
        art(parent);
        LinearLayout p=inset(parent,wide?12:8);
        if (!layout.split) playRow(p);
        showStatus(p);
        resume(p);
        if (!get("original").isEmpty()&&!exists("original"))
            banner(p,"The original game is no longer in app storage. Choose Find it to copy it again.",BAD);
        if (!compatibleData(get("bundle"))) {
            banner(p,"Remade data is missing or incompatible. Choose the matching signed release folder in Updates.",AMBER);
            button(p,"Updates",false,()->go(8));
        }
        int[] pages=wide?new int[]{4,2,3,5}:new int[]{4,2,1,3,5,6,7,8};
        LinearLayout row=p;
        for (int i=0;i<pages.length;i++) {
            int dest=pages[i];
            if (layout.grid && i%2==0) row=stack(p,true);
            LinearLayout card=stack(row,false);
            if (layout.grid) {
                LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,FILL,1);
                lp.bottomMargin=dp(8);
                if (i%2==0) lp.rightMargin=dp(8);
                card.setLayoutParams(lp);
            }
            card.setMinimumHeight(dp(wide?96:dest>=6?56:64));
            card.setGravity(Gravity.CENTER_VERTICAL);
            action(card,wide?0xff101113:INK,wide?LINE:0,()->go(dest));
            card.setPadding(wide?dp(14):0,dp(6),wide?dp(14):0,dp(6));
            if (!wide) {
                View divider=new View(this);
                divider.setBackgroundColor(LINE);
                p.addView(divider,new LinearLayout.LayoutParams(FILL,1));
            }
            TextView title=line(card,wide&&dest==4?"THE ORIGINAL":PAGES[dest].toUpperCase(Locale.ROOT),16,wide?AMBER:WHITE);
            title.setPadding(0,0,0,dp(3));
            if (wide) { title.setTextSize(12); title.setLetterSpacing(.12f); title.setTypeface(semi); }
            int color=dest==4?(exists("original")?GOOD:BAD):AMBER;
            if (dest<6) {
                GradientDrawable dot=fill(color,0,0);
                dot.setBounds(0,0,dp(8),dp(8));
                title.setCompoundDrawables(dot,null,null,null);
                title.setCompoundDrawablePadding(dp(8));
            }
            String value;
            switch (dest) {
                case 1: value=get("quality").isEmpty()?"Game settings":"Quality level "+get("quality"); break;
                case 2: value=exists("tracks")?"Original tracks available":"Remade soundtrack"; break;
                case 3: value="Touch and connected devices"; break;
                case 4: value=exists("original")?"Mercenaries copied in":"Choose a folder or ZIP"; break;
                case 5: value="No active addons in this build."; break;
                default: continue;
            }
            line(card,value,15,WHITE).setPadding(0,0,0,0);
        }
        if (!wide) line(p,Config.VERSION+"   /   "+Config.BUILD+"   /   arm64",12,MUTED);
    }
    private void files(LinearLayout parent,boolean first) {
        if (first) {
            View accent=new View(this);
            accent.setBackgroundColor(AMBER);
            parent.addView(accent,new LinearLayout.LayoutParams(FILL,dp(2)));
            wordmark(parent,140,false);
        }
        LinearLayout p=inset(parent,first?0:8);
        LinearLayout info=stack(p,layout.split);
        LinearLayout main=stack(info,false);
        if (layout.split) main.setLayoutParams(new LinearLayout.LayoutParams(0,WRAP,1));
        boolean present=exists("original");
        if (first) line(main,"OPENMERCS NEEDS THE ORIGINAL GAME",22,Color.WHITE);
        showStatus(main);
        resume(main);
        if (present) {
            line(main,"THE ORIGINAL",16,AMBER);
            line(main,get("originalReport"),14,WHITE);
            button(main,"Check again",false,()->work(()->{
                String report=check(new File(get("original")),false);
                prefs.edit().putString("originalReport",report).commit();
                return report;
            }));
        } else if (notice.isEmpty()) {
            line(main,"OpenMercs plays MechWarrior 2: Mercenaries from your own copy. Choose the game folder or a ZIP of it. Keep this screen open while the files are copied.",14,WHITE);
        }
        View folder=sourceOption(main,present?"Choose another folder":"Choose the game's folder",
            "The folder containing MW2.PRJ",ORIGINAL);
        sourceOption(main,"Choose a ZIP","An archive of your installed game",ORIGINAL+1);
        LinearLayout storage=stack(info,false);
        if (layout.split) {
            LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(dp(Math.min(280,layout.content/3)),WRAP);
            lp.leftMargin=dp(24);
            storage.setLayoutParams(lp);
        }
        line(storage,"ON THIS PHONE",16,AMBER);
        line(storage,"Needs about 170 MiB. "+getFilesDir().getUsableSpace()/Media.MIB+" MiB free.",12,WHITE);
        line(storage,"Only the private copy in app storage is used. Your original files stay where they are.",14,MUTED);
        if (present) button(p,"Continue",true,()->go(0));
        else folder.requestFocus();
        if (first) button(p,"Home",false,()->go(0));
    }

    private View sourceOption(LinearLayout parent,String title,String caption,int kind) {
        LinearLayout option=stack(parent,false);
        action(option,0xff101113,LINE,()->pick(kind));
        option.setMinimumHeight(dp(wide?56:72));
        option.setGravity(Gravity.CENTER_VERTICAL);
        option.setPadding(dp(14),dp(6),dp(14),dp(6));
        ((LinearLayout.LayoutParams)option.getLayoutParams()).bottomMargin=dp(8);
        line(option,title.toUpperCase(Locale.ROOT),16,WHITE).setPadding(0,0,0,dp(3));
        line(option,caption,12,MUTED).setPadding(0,0,0,0);
        return option;
    }

    private void controllers(LinearLayout p) {
        line(p,"Use A to select and B to go back. Touch stays available.",14,MUTED);
        line(p,"GAMEPADS AND FLIGHT DEVICES",16,AMBER);
        int connected=0;
        for (int id:InputDevice.getDeviceIds()) {
            InputDevice d=InputDevice.getDevice(id);
            if (d!=null&&!d.isVirtual()&&(d.supportsSource(InputDevice.SOURCE_GAMEPAD)
                    ||d.supportsSource(InputDevice.SOURCE_JOYSTICK))) {
                line(p,"Connected  ·  "+d.getName(),15,GOOD);
                connected++;
            }
        }
        if (connected==0) line(p,"No gamepad or flight device connected.",15,WHITE);
        line(p,"Configure bindings in the game's Controls menu.",14,MUTED);
        button(p,"Bluetooth settings",false,()->external(new Intent(Settings.ACTION_BLUETOOTH_SETTINGS)));
        button(p,"Refresh devices",false,this::render);
        line(p,"TYPING",16,AMBER);
        line(p,"Text fields use the phone's own keyboard. Choose Built-in keyboard to type with the game's keys instead. A gamepad always uses the game's keys.",14,MUTED);
        choices(p,"keyboard",new String[]{"",TextEntryRules.OWN_KEYBOARD},new String[]{"Phone keyboard","Built-in keyboard"});
    }

    private void external(Intent intent) {
        try { startActivity(intent); }
        catch (ActivityNotFoundException | SecurityException e) {
            notice="Android settings unavailable. Check device permissions and try again.";
            render();
        }
    }

    private void cancelWork() {
        cancel=true;
        notice="Cancelling…";
        status.setText(notice);
    }

    private void render() {
        Configuration config=getResources().getConfiguration();
        float density=getResources().getDisplayMetrics().density;
        layout=new LauncherLayout(config.orientation==Configuration.ORIENTATION_LANDSCAPE,
            config.screenWidthDp,Math.round(sideLeft/density),Math.round(sideRight/density),config.fontScale);
        wide=layout.rail;
        boolean first=page==4&&!exists("original");
        LinearLayout row=stack(null,true);
        row.setBackgroundColor(INK);
        row.setOnApplyWindowInsetsListener((v,in)->{
            int left=in.getSystemWindowInsetLeft(),right=in.getSystemWindowInsetRight();
            int top=in.getSystemWindowInsetTop(),bottom=in.getSystemWindowInsetBottom();
            if (Build.VERSION.SDK_INT>=30) {
                Insets safe=in.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout()
                    | WindowInsets.Type.mandatorySystemGestures());
                left=Math.max(left,safe.left);
                right=Math.max(right,safe.right);
                top=Math.max(top,safe.top);
                bottom=Math.max(bottom,safe.bottom);
            }
            if (Build.VERSION.SDK_INT>=28 && in.getDisplayCutout()!=null) {
                DisplayCutout cut=in.getDisplayCutout();
                left=Math.max(left,cut.getSafeInsetLeft());
                top=Math.max(top,cut.getSafeInsetTop());
                right=Math.max(right,cut.getSafeInsetRight());
                bottom=Math.max(bottom,cut.getSafeInsetBottom());
            }
            v.setPadding(left,top,right,bottom);
            if (left!=sideLeft || right!=sideRight) {
                sideLeft=left; sideRight=right;
                v.post(()->{ if (v.isAttachedToWindow()) render(); });
            }
            return in;
        });
        if (wide && !busy && !first) nav(panel(row,LauncherLayout.RAIL,RAISED));
        LinearLayout parent=panel(row,0,INK);
        setContentView(row);
        row.requestApplyInsets();
        if (busy) {
            LinearLayout p=inset(parent,16);
            line(p,installing?"PREPARING UPDATE":"CHECKING FILES",22,WHITE);
            banner(p,notice,AMBER);
            ProgressBar bar=new ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal);
            bar.setIndeterminate(true);
            bar.setIndeterminateTintList(android.content.res.ColorStateList.valueOf(AMBER));
            p.addView(bar);
            line(p,"Keep OpenMercs open until this step finishes.",14,MUTED);
            if (!installing) button(p,"Cancel",false,this::cancelWork).requestFocus();
            return;
        }
        if (page==0) { home(parent); return; }
        if (!first) {
            LinearLayout header=stack(parent,true);
            header.setGravity(Gravity.CENTER_VERTICAL);
            header.setPadding(dp(wide?24:16),dp(4),dp(16),dp(4));
            header.setMinimumHeight(dp(56));
            if (!wide) {
                header.setBackgroundColor(RAISED);
                Button back=button(header,"‹",false,()->go(0));
                back.setContentDescription("Back to Home");
                LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(dp(48),WRAP);
                lp.rightMargin=dp(12);
                back.setLayoutParams(lp);
            }
            line(header,PAGES[page].toUpperCase(Locale.ROOT),22,Color.WHITE);
        }
        if (page==4) { files(parent,first);return; }
        LinearLayout p=inset(parent,8);
        showStatus(p);
        resume(p);
        String build=Config.VERSION+"   /   "+Config.BUILD+"   /   arm64";
        switch (page) {
            case 1:
                line(p,"Quality level",15,WHITE);
                choices(p,"quality",new String[]{"","low","medium","high","max"});
                line(p,"The selected override applies when you start the game. Choose Game settings to follow the saved profile. Set other graphics options in the game.",14,MUTED);
                break;
            case 2:
                line(p,"Choose Remade or Original in the career’s Sound menu. Import your own numbered CD tracks here.",14,WHITE);
                if (!get("tracksReport").isEmpty()) line(p,get("tracksReport"),14,AMBER);
                pickButtons(p,TRACKS);
                line(p,"Music volume",16,WHITE);
                choices(p,"volume",new String[]{"","0","0.25","0.55","0.85","1"});
                break;
            case 3: controllers(p); break;
            case 5:
                banner(p,"An addon that changes the rules makes a flight Custom. Players joining the same game need matching gameplay addons.",AMBER);
                line(p,"ACTIVE PROFILE",16,AMBER);
                line(p,"No active addons in this build.",15,WHITE);
                line(p,"Android accepts signed game data through Updates. Importing addon folders and changing load order are unavailable.",14,MUTED);
                button(p,"Updates",false,()->go(8));
                break;
            case 6:
                line(p,"Local diagnostic summary. No report is sent.",14,WHITE);
                line(p,build+"\nAndroid API "+Build.VERSION.SDK_INT+"\n"+get("originalReport")+"\n"+get("tracksReport"),14,WHITE);
                break;
            case 7:
                line(p,Config.LABEL+"\n"+build+"\nPlayer-supplied originals stay on this device.",14,WHITE);
                button(p,"Application details",false,()->external(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                    Uri.parse("package:"+getPackageName()))));
                break;
            case 8:
                line(p,"Installed   "+build+"\n"+("stable".equals(Config.CHANNEL)?"Stable":"Local")+" channel. Select the signed release folder to install data or check for an update. Select it again to resume verified parts.",14,WHITE);
                button(p,"Choose release folder",false,()->pick(PACK));
                if (offered!=null) {
                    line(p,offered.summary,16,AMBER);
                    button(p,"Install update",true,this::install);
                    button(p,"Later",false,()->go(0));
                }
                if (compatibleData(get("previous"))) button(p,"Restore previous data",false,()->{
                    prefs.edit().putString("bundle",get("previous")).putString("previous",get("bundle")).apply();
                    go(0);
                });
                break;
        }
    }

    private void choices(LinearLayout p,String key,String[] values) {
        choices(p,key,values,null);
    }

    private void choices(LinearLayout p,String key,String[] values,String[] labels) {
        int columns=layout.columns(values.length-1,getResources().getConfiguration().fontScale);
        LinearLayout row=p;
        for (int i=0;i<values.length;i++) {
            String value=values[i];
            boolean current=value.equals(get(key));
            if (i>0&&(i-1)%columns==0) row=stack(p,true);
            String label=labels!=null?labels[i]:value.isEmpty()?"Game settings":value;
            Button b=button(row,label,false,()->{
                if (!value.equals(get(key))) prefs.edit().putString(key,value).apply();
                render();
            });
            if (i>0) {
                LinearLayout.LayoutParams lp=new LinearLayout.LayoutParams(0,WRAP,1);
                if ((i-1)%columns>0) lp.leftMargin=dp(LauncherLayout.GAP);
                lp.bottomMargin=dp(8);
                b.setLayoutParams(lp);
                b.setPadding(dp(4),dp(6),dp(4),dp(6));
            }
            b.setSelected(current);
            if (current) {
                b.setTextColor(INK);
                b.setBackground(fill(AMBER,BRIGHT,2));
                b.setOnFocusChangeListener((v,focused)->v.setBackground(fill(AMBER,focused?Color.WHITE:AMBER,2)));
                b.requestFocus();
            }
        }
    }

    private void pickButtons(LinearLayout p, int kind) {
        button(p,"Choose folder",false,()->pick(kind));
        button(p,"Choose ZIP",false,()->pick(kind+1));
    }

    private void pick(int kind) {
        boolean zip = kind%2==1;
        Intent i = new Intent(zip?Intent.ACTION_OPEN_DOCUMENT:Intent.ACTION_OPEN_DOCUMENT_TREE);
        if (zip) i.addCategory(Intent.CATEGORY_OPENABLE).setType("application/zip");
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        try { startActivityForResult(i,kind); }
        catch (ActivityNotFoundException | SecurityException e) {
            notice="Android file picker unavailable. Check Files and app permissions, then try again.";
            render();
        }
    }

    private void play() {
        if (WRITER.get() || busy || playing || !getPackageManager().getPackageInstaller().getMySessions().isEmpty()) {
            notice="Finish the pending installation first."; render(); return;
        }
        Intent game = new Intent(this,Game.class).putExtra("MERCS_PRJ",get("original"));
        if (exists("tracks")) game.putExtra("MERCS_ORIGINAL_MUSIC",get("tracks"));
        String bundle = get("bundle");
        if (compatibleData(bundle)) game.putExtra("MERCS_ANDROID_BUNDLE",bundle);
        if (!get("quality").isEmpty()) game.putExtra("MERCS_QUALITY",get("quality"));
        if (!get("volume").isEmpty()) game.putExtra("MERCS_MUSIC_VOLUME",get("volume"));
        String keyboard=TextEntryRules.keyboardExtra(get("keyboard"));
        if (keyboard!=null) game.putExtra(TextEntryRules.KEYBOARD_EXTRA,keyboard);
        prefs.edit().putString("started","yes").commit();
        playing=true;
        try { startActivityForResult(game,PLAY); }
        catch (ActivityNotFoundException | SecurityException e) {
            playing=false;
            prefs.edit().remove("started").apply();
            notice="Game unavailable. Check the installed application and try again.";
            render();
        }
    }

    @Override protected void onActivityResult(int kind, int result, Intent data) {
        super.onActivityResult(kind,result,data);
        if (kind==PLAY) {
            playing=false;
            prefs.edit().remove("started").apply();
            notice=result==RESULT_OK?"Game closed":"Game interrupted. Your files are retained.";
            render();
        } else if (result==RESULT_OK && data!=null && data.getData()!=null) {
            Uri uri = data.getData();
            if (kind==PACK) offered=null;
            work(()->bringIn(kind,uri));
        }
    }

    private interface Task { String run() throws Exception; }

    private void work(Task task) {
        if (busy || playing || !WRITER.compareAndSet(false,true)) {
            if (!busy) {
                installing=false;
                notice="Finish the current operation before starting another.";
                render();
            }
            return;
        }
        busy=true;
        cancel=false;
        lastProgress=0;
        notice="Checking files…";
        prefs.edit().putBoolean("importing",true).apply();
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        render();
        new Thread(()->{
            String message;
            try {
                if (exists("incomplete")) {
                    Media.discard(new File(get("incomplete")));
                    prefs.edit().remove("incomplete").commit();
                }
                message=task.run();
            }
            catch (java.security.NoSuchAlgorithmException e) { message="This Android version lacks Ed25519 verification."; }
            catch (Exception | LinkageError e) { message=LauncherLayout.problem(e.getMessage()); }
            String done=message;
            runOnUiThread(()->{
                prefs.edit().remove("importing").apply();
                WRITER.set(false);
                installing=false;
                busy=false;
                getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                notice=done;
                if (!isDestroyed()) render();
            });
        },"Media import").start();
    }

    private void progress(long n) throws IOException {
        if (cancel) throw new IOException("Cancelled");
        if (n-lastProgress>=Media.MIB) {
            lastProgress=n;
            runOnUiThread(()->{
                if (busy && !cancel && !isDestroyed()) {
                    notice="Processed "+n/Media.MIB+" MiB";
                    status.setText(notice);
                }
            });
        }
    }

    private String check(File path, boolean music) throws IOException {
        System.loadLibrary("main");
        String report=validate(path.getAbsolutePath(),music);
        if (report==null) throw new IOException(music?"Check track numbers and audio format":"Invalid MW2.PRJ");
        return report;
    }

    private String bringIn(int kind, Uri uri) throws Exception {
        Documents docs = new Documents(getContentResolver(),uri);
        File root = Files.createTempDirectory(getFilesDir().toPath(),"media-").toFile();
        boolean keep=false;
        try {
            if (!prefs.edit().putString("incomplete",root.getPath()).commit())
                throw new IOException("Cannot journal import");
            if (kind==PACK) {
                Release pack=new Release(getApplicationContext(),this::progress,docs.release());
                pack.stage(root);
                progress(0);
                if (pack.code==Config.CODE) {
                    if (pack.data==null) return "This version is installed. No data in this pack.";
                    if (!prefs.edit().remove("incomplete").putString("previous",get("bundle")).putString("bundle",root.getPath()).commit())
                        throw new IOException("Cannot save data location");
                    keep=true;
                    return "Installed signed data. "+pack.summary;
                }
                if (!prefs.edit().remove("incomplete").commit()) throw new IOException("Cannot stage update");
                offered=pack;
                keep=true;
                return "Update verified. Android will ask before installing.";
            }
            Media media=new Media(root,this::progress);
            if (kind%2==1) {
                File zip=new File(getCacheDir(),"picked.zip");
                try {
                    try (InputStream in=docs.open(uri); OutputStream out=new FileOutputStream(zip)) {
                        long n=0;
                        for (int len; (len=in.read(media.buf))!=-1;) {
                            if ((n+=len)>2048*Media.MIB) throw new IOException("ZIP too large");
                            progress(n);
                            out.write(media.buf,0,len);
                        }
                    }
                    lastProgress=0;
                    media.unpack(zip);
                } finally { Files.deleteIfExists(zip.toPath()); }
            } else docs.copy(media);
            boolean music=kind>=TRACKS;
            if (!prefs.edit().remove("incomplete").putString("stagedMedia",root.getPath())
                    .putBoolean("stagedMusic",music).commit()) throw new IOException("Cannot journal media");
            keep=true;
            return activate(root,music);
        } finally {
            if (!keep) Media.discard(root);
        }
    }

    private String activate(File root, boolean music) throws IOException {
        File match;
        String report;
        try {
            match=Media.locate(root,music);
            report=check(match,music);
            progress(0);
        } catch (IOException e) {
            prefs.edit().remove("stagedMedia").commit();
            Media.discard(root);
            throw e;
        }
        String key=music?"tracks":"original";
        if (!prefs.edit().remove("stagedMedia").putString(key,match.getPath())
                .putString(key+"Report",report).commit()) throw new IOException("Cannot save media location");
        return "Validated private copy.";
    }

    private void install() {
        if (!getPackageManager().canRequestPackageInstalls()) {
            notice="Android requires permission to install updates. Return here and tap Install again.";
            render();
            external(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,Uri.parse("package:"+getPackageName())));
            return;
        }
        if (!getPackageManager().getPackageInstaller().getMySessions().isEmpty()) {
            notice="Finish the pending installation first."; render(); return;
        }
        installing=true;
        Release pack=offered;
        work(()->{
            if (!prefs.edit().putString("pending"+pack.code,pack.data==null?"":pack.data.getPath()).commit())
                throw new IOException("Cannot save pending data");
            try {
                pack.install();
            } catch (Exception failure) {
                prefs.edit().remove("pending"+pack.code).commit();
                throw failure;
            }
            return "Waiting for Android confirmation";
        });
    }
}
