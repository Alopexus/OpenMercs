package com.openmercs.review.gl1;

import android.text.InputType;
import android.view.inputmethod.EditorInfo;

// The phone's own keyboard's rules (ADR 0316), off a device. Compiled
// against the SDK's android.jar so each value is checked against Android's
// own constant (javac inlines them: the run needs no Android class). From
// the repository root with an isolated output directory on the host:
// javac -encoding UTF-8 --release 8 -classpath <sdk>/platforms/android-36/android.jar -d <out> crates/mercs-client-android/java/TextEntryRules.java tools/android/TextEntryTests.java
// java -cp <out> com.openmercs.review.gl1.TextEntryTests
public final class TextEntryTests {
    private static int passed;
    static void check(boolean value) {
        if (!value) throw new AssertionError("Text entry check "+(passed+1));
        passed++;
    }
    private static double channel(int value) {
        double c=(value&255)/255.0;
        return c<=0.04045?c/12.92:Math.pow((c+0.055)/1.055,2.4);
    }
    private static double luminance(int rgb) {
        return 0.2126*channel(rgb>>16)+0.7152*channel(rgb>>8)+0.0722*channel(rgb);
    }
    public static void main(String[] args) {
        // The activity may supply a white edit box. Require an opaque,
        // dark field and readable text even over that background.
        int background=TextEntryRules.FIELD_BACKGROUND;
        double light=luminance(TextEntryRules.FIELD_TEXT), dark=luminance(background);
        double contrast=(Math.max(light,dark)+0.05)/(Math.min(light,dark)+0.05);
        if ((background>>>24)!=255 || dark>=light || contrast<4.5)
            throw new AssertionError("Phone entry text contrast "+contrast);
        passed++;

        // Every value is Android's.
        check(TextEntryRules.CLASS_TEXT==InputType.TYPE_CLASS_TEXT);
        check(TextEntryRules.CLASS_NUMBER==InputType.TYPE_CLASS_NUMBER);
        check(TextEntryRules.CAP_SENTENCES==InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        check(TextEntryRules.AUTO_CORRECT==InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
        check(TextEntryRules.NO_SUGGESTIONS==InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        check(TextEntryRules.VARIATION_URI==InputType.TYPE_TEXT_VARIATION_URI);
        check(TextEntryRules.VARIATION_SHORT_MESSAGE==InputType.TYPE_TEXT_VARIATION_SHORT_MESSAGE);
        check(TextEntryRules.VARIATION_PERSON_NAME==InputType.TYPE_TEXT_VARIATION_PERSON_NAME);
        check(TextEntryRules.VARIATION_PASSWORD==InputType.TYPE_TEXT_VARIATION_PASSWORD);
        check(TextEntryRules.VARIATION_FILTER==InputType.TYPE_TEXT_VARIATION_FILTER);
        check(TextEntryRules.NUMBER_SIGNED==InputType.TYPE_NUMBER_FLAG_SIGNED);
        check(TextEntryRules.NUMBER_DECIMAL==InputType.TYPE_NUMBER_FLAG_DECIMAL);
        check(TextEntryRules.ACTION_NONE==EditorInfo.IME_ACTION_NONE);
        check(TextEntryRules.ACTION_SEND==EditorInfo.IME_ACTION_SEND);
        check(TextEntryRules.ACTION_NEXT==EditorInfo.IME_ACTION_NEXT);
        check(TextEntryRules.ACTION_DONE==EditorInfo.IME_ACTION_DONE);
        check(TextEntryRules.FLAG_NO_PERSONALIZED_LEARNING==EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
        check(TextEntryRules.FLAG_NO_FULLSCREEN==EditorInfo.IME_FLAG_NO_FULLSCREEN);
        check(TextEntryRules.FLAG_NO_EXTRACT_UI==EditorInfo.IME_FLAG_NO_EXTRACT_UI);

        // The client's numbers (osk_system::Kind::code, action_code).
        check(TextEntryRules.PLAIN==0 && TextEntryRules.NAME==1 && TextEntryRules.SEARCH==2
            && TextEntryRules.PASSWORD==3 && TextEntryRules.ADDRESS==4 && TextEntryRules.NUMBER==5
            && TextEntryRules.CHAT==6);
        check(TextEntryRules.DONE==0 && TextEntryRules.NEXT==1 && TextEntryRules.SEND==2);

        // Each kind's input type.
        int text=InputType.TYPE_CLASS_TEXT;
        int none=InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
        check(TextEntryRules.inputType(TextEntryRules.PLAIN)==text);
        check(TextEntryRules.inputType(TextEntryRules.NAME)==(text|InputType.TYPE_TEXT_VARIATION_PERSON_NAME
            |InputType.TYPE_TEXT_FLAG_CAP_SENTENCES|none));
        check(TextEntryRules.inputType(TextEntryRules.SEARCH)==(text|InputType.TYPE_TEXT_VARIATION_FILTER|none));
        int password=TextEntryRules.inputType(TextEntryRules.PASSWORD);
        check(password==(text|InputType.TYPE_TEXT_VARIATION_PASSWORD));
        check((password&InputType.TYPE_MASK_VARIATION)==InputType.TYPE_TEXT_VARIATION_PASSWORD);
        check(TextEntryRules.inputType(TextEntryRules.ADDRESS)==(text|InputType.TYPE_TEXT_VARIATION_URI|none));
        check(TextEntryRules.inputType(TextEntryRules.NUMBER)==(InputType.TYPE_CLASS_NUMBER
            |InputType.TYPE_NUMBER_FLAG_DECIMAL|InputType.TYPE_NUMBER_FLAG_SIGNED));
        check(TextEntryRules.inputType(TextEntryRules.CHAT)==(text|InputType.TYPE_TEXT_VARIATION_SHORT_MESSAGE
            |InputType.TYPE_TEXT_FLAG_CAP_SENTENCES|InputType.TYPE_TEXT_FLAG_AUTO_CORRECT));
        check(TextEntryRules.inputType(99)==text);
        // A name, a search and an address are never corrected; a chat line is.
        for (int kind:new int[]{TextEntryRules.NAME,TextEntryRules.SEARCH,TextEntryRules.ADDRESS})
            check((TextEntryRules.inputType(kind)&none)!=0
                && (TextEntryRules.inputType(kind)&InputType.TYPE_TEXT_FLAG_AUTO_CORRECT)==0);
        // No field is multi-line: Enter is the last key.
        for (int kind=0;kind<=6;kind++)
            check((TextEntryRules.inputType(kind)&InputType.TYPE_TEXT_FLAG_MULTI_LINE)==0);

        // The action key and the flags: never the full-screen editor.
        int flags=EditorInfo.IME_FLAG_NO_EXTRACT_UI|EditorInfo.IME_FLAG_NO_FULLSCREEN;
        check(TextEntryRules.imeOptions(TextEntryRules.NAME,TextEntryRules.NEXT)==(EditorInfo.IME_ACTION_NEXT|flags));
        check(TextEntryRules.imeOptions(TextEntryRules.PLAIN,TextEntryRules.DONE)==(EditorInfo.IME_ACTION_DONE|flags));
        check(TextEntryRules.imeOptions(TextEntryRules.CHAT,TextEntryRules.SEND)==(EditorInfo.IME_ACTION_SEND|flags));
        check(TextEntryRules.imeOptions(TextEntryRules.PASSWORD,TextEntryRules.DONE)
            ==(EditorInfo.IME_ACTION_DONE|flags|EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING));
        for (int kind=0;kind<=6;kind++) for (int action=0;action<=2;action++) {
            int options=TextEntryRules.imeOptions(kind,action);
            check((options&EditorInfo.IME_FLAG_NO_EXTRACT_UI)!=0 && (options&EditorInfo.IME_FLAG_NO_FULLSCREEN)!=0);
            check((options&EditorInfo.IME_MASK_ACTION)!=EditorInfo.IME_ACTION_NONE);
        }
        check(TextEntryRules.label(TextEntryRules.NEXT).equals("NEXT"));
        check(TextEntryRules.label(TextEntryRules.DONE).equals("DONE"));
        check(TextEntryRules.label(TextEntryRules.SEND).equals("SEND"));
        check(TextEntryRules.how(TextEntryRules.NEXT).equals("next"));
        check(TextEntryRules.how(TextEntryRules.DONE).equals("done"));
        check(TextEntryRules.how(TextEntryRules.SEND).equals("send"));

        // The last key: any action offered, Enter on its press, not NONE.
        check(TextEntryRules.pressed(EditorInfo.IME_ACTION_NEXT,false,false));
        check(TextEntryRules.pressed(EditorInfo.IME_ACTION_DONE,false,false));
        check(TextEntryRules.pressed(EditorInfo.IME_ACTION_GO,false,false));
        check(TextEntryRules.pressed(EditorInfo.IME_NULL,true,true));
        check(!TextEntryRules.pressed(EditorInfo.IME_NULL,true,false));
        check(!TextEntryRules.pressed(EditorInfo.IME_ACTION_NONE,false,false));

        // The launcher's setting: the built-in keyboard by its word alone.
        check("own".equals(TextEntryRules.keyboardExtra("own")));
        check(TextEntryRules.keyboardExtra("")==null);
        check(TextEntryRules.keyboardExtra(null)==null);
        check(TextEntryRules.keyboardExtra("phone")==null);
        check(TextEntryRules.KEYBOARD_EXTRA.equals("MERCS_ANDROID_KEYBOARD"));

        // The inbox: notes of three words in order, a burst of changes as
        // its last, another entry's change kept apart, emptied by a drain.
        TextEntryRules.Inbox inbox=new TextEntryRules.Inbox();
        check(inbox.drain().length==0);
        inbox.post(7,TextEntryRules.CHANGED,"G");
        inbox.post(7,TextEntryRules.CHANGED,"Gr");
        inbox.post(7,TextEntryRules.CHANGED,"Grey");
        inbox.post(7,TextEntryRules.SEND_KEY,"Grey");
        inbox.post(7,TextEntryRules.CHANGED,"");
        inbox.post(8,TextEntryRules.CHANGED,"K");
        inbox.post(8,TextEntryRules.DISMISSED,null);
        String[] words=inbox.drain();
        check(java.util.Arrays.equals(words,new String[]{"7","text","Grey","7","send","Grey","7","text","",
            "8","text","K","8","dismissed",""}));
        check(inbox.drain().length==0);
        System.out.println(passed+" Android text entry checks passed");
    }
}
