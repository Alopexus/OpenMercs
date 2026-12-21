package com.openmercs.review.gl1;

import android.app.NativeActivity;
import android.os.Bundle;
import android.system.Os;

public final class Game extends NativeActivity {
    // The phone's own keyboard for the game's text fields (ADR 0316).
    private final TextEntry entry = new TextEntry(this);

    @Override protected void onCreate(Bundle state) {
        try {
            Os.setenv("MERCS_ANDROID_MANAGED", "1", true);
            for (String key : new String[]{"MERCS_PRJ", "MERCS_ORIGINAL_MUSIC", "MERCS_QUALITY",
                                           "MERCS_ANDROID_BUNDLE", "MERCS_MUSIC_VOLUME",
                                           TextEntryRules.KEYBOARD_EXTRA}) {
                String value = getIntent().getStringExtra(key);
                if ("MERCS_ANDROID_BUNDLE".equals(key)
                        && !RuntimeData.current(getFilesDir(),value,Config.VERSION,Config.CODE,Config.BUILD))
                    value = null;
                if (value != null) Os.setenv(key, value, true);
                else Os.unsetenv(key);
            }
        } catch (android.system.ErrnoException e) {
            throw new IllegalStateException(e);
        }
        super.onCreate(state);
    }

    // The entry goes with the game's window: its text is handed back as a
    // dismissal, and nothing outlives the activity.
    @Override protected void onPause() {
        entry.pause();
        super.onPause();
    }

    @Override protected void onDestroy() {
        entry.pause();
        super.onDestroy();
    }

    // The native client's calls (android.rs's SystemEntry), on its own
    // thread, by name through JNI. Nothing here calls the client.
    boolean textEntryOpen(int serial, String label, String text, int kind, int action, int limit) {
        return entry.open(serial, label, text, kind, action, limit);
    }

    String[] textEntryTake() {
        return entry.take();
    }

    void textEntryClose(int serial) {
        entry.close(serial);
    }
}
