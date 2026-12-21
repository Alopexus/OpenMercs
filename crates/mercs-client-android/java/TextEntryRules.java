package com.openmercs.review.gl1;

import java.util.ArrayList;

// The phone's own keyboard for the game's text fields (ADR 0316): what
// TextEntry does that needs no device, so the host's JVM can check it
// (tools/android/TextEntryTests.java). No Android class is named here.
final class TextEntryRules {
    private TextEntryRules() {}

    static final int FIELD_BACKGROUND=0xff202329, FIELD_TEXT=0xffede6d8;

    // A field's kind, as the client's osk_system::Kind::code numbers it.
    static final int PLAIN=0, NAME=1, SEARCH=2, PASSWORD=3, ADDRESS=4, NUMBER=5, CHAT=6;
    // A field's last key, as the client's osk_system::action_code numbers it.
    static final int DONE=0, NEXT=1, SEND=2;
    // What the entry says, as the client's osk_system::notes_from reads it.
    static final String CHANGED="text", NEXT_KEY="next", DONE_KEY="done", SEND_KEY="send",
        DISMISSED="dismissed", FAILED="failed";
    // The launcher's setting, carried to the game as an environment variable.
    static final String KEYBOARD_EXTRA="MERCS_ANDROID_KEYBOARD", OWN_KEYBOARD="own";

    // android.text.InputType and android.view.inputmethod.EditorInfo values
    // (TextEntryTests checks each against the SDK it is compiled with).
    static final int CLASS_TEXT=0x1, CLASS_NUMBER=0x2,
        CAP_SENTENCES=0x4000, AUTO_CORRECT=0x8000, NO_SUGGESTIONS=0x80000,
        VARIATION_URI=0x10, VARIATION_SHORT_MESSAGE=0x40, VARIATION_PERSON_NAME=0x60,
        VARIATION_PASSWORD=0x80, VARIATION_FILTER=0xb0,
        NUMBER_SIGNED=0x1000, NUMBER_DECIMAL=0x2000;
    static final int ACTION_NONE=1, ACTION_SEND=4, ACTION_NEXT=5, ACTION_DONE=6,
        FLAG_NO_PERSONALIZED_LEARNING=0x1000000, FLAG_NO_FULLSCREEN=0x2000000,
        FLAG_NO_EXTRACT_UI=0x10000000;

    // The input type for a field of this kind. A name is capitalised and,
    // with a search and an address, never rewritten by the keyboard's
    // corrections; a password is masked; a chat line is corrected.
    static int inputType(int kind) {
        switch (kind) {
            case NAME: return CLASS_TEXT|VARIATION_PERSON_NAME|CAP_SENTENCES|NO_SUGGESTIONS;
            case SEARCH: return CLASS_TEXT|VARIATION_FILTER|NO_SUGGESTIONS;
            case PASSWORD: return CLASS_TEXT|VARIATION_PASSWORD;
            case ADDRESS: return CLASS_TEXT|VARIATION_URI|NO_SUGGESTIONS;
            case NUMBER: return CLASS_NUMBER|NUMBER_DECIMAL|NUMBER_SIGNED;
            case CHAT: return CLASS_TEXT|VARIATION_SHORT_MESSAGE|CAP_SENTENCES|AUTO_CORRECT;
            default: return CLASS_TEXT;
        }
    }

    // The keyboard's action key is the field's last key. Never the
    // keyboard's full-screen editor: in landscape it would hide the game,
    // and a search's list would not be seen filtering. A password is not
    // learnt by the keyboard.
    static int imeOptions(int kind, int action) {
        int key=action==NEXT?ACTION_NEXT:action==SEND?ACTION_SEND:ACTION_DONE;
        int options=key|FLAG_NO_EXTRACT_UI|FLAG_NO_FULLSCREEN;
        if (kind==PASSWORD) options|=FLAG_NO_PERSONALIZED_LEARNING;
        return options;
    }

    // The entry's own button, as the game's keyboard names its last key.
    static String label(int action) {
        return action==NEXT?"NEXT":action==SEND?"SEND":"DONE";
    }

    // The note the last key sends.
    static String how(int action) {
        return action==NEXT?NEXT_KEY:action==SEND?SEND_KEY:DONE_KEY;
    }

    // Whether an editor action is the field's last key: any action the
    // keyboard offers, or Enter (a physical keyboard's: no action, a key
    // event, counted on its press only). IME_ACTION_NONE is not.
    static boolean pressed(int actionId, boolean keyEvent, boolean keyDown) {
        if (keyEvent) return keyDown;
        return actionId!=ACTION_NONE;
    }

    // The launcher's saved choice as the game's extra: the built-in
    // keyboard, or nothing (the phone's own, the default).
    static String keyboardExtra(String saved) {
        return OWN_KEYBOARD.equals(saved)?OWN_KEYBOARD:null;
    }

    // What the entry said, waiting for the client: posted on the UI thread,
    // drained on the client's, three words a note (serial, what, text). A
    // change following a change of the same entry replaces it, so a burst
    // of typing waits as one note.
    static final class Inbox {
        private final ArrayList<String> words=new ArrayList<>();

        synchronized void post(int serial, String what, String text) {
            String number=Integer.toString(serial);
            int n=words.size();
            if (CHANGED.equals(what) && n>=3 && CHANGED.equals(words.get(n-2))
                    && number.equals(words.get(n-3))) {
                words.set(n-1,text==null?"":text);
                return;
            }
            words.add(number);
            words.add(what);
            words.add(text==null?"":text);
        }

        synchronized String[] drain() {
            String[] out=words.toArray(new String[0]);
            words.clear();
            return out;
        }
    }
}
