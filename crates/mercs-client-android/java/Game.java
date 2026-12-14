package com.openmercs.review.gl1;

import android.app.NativeActivity;
import android.os.Bundle;
import android.system.Os;

public final class Game extends NativeActivity {
    @Override protected void onCreate(Bundle state) {
        try {
            Os.setenv("MERCS_ANDROID_MANAGED", "1", true);
            for (String key : new String[]{"MERCS_PRJ", "MERCS_ORIGINAL_MUSIC", "MERCS_QUALITY",
                                           "MERCS_ANDROID_BUNDLE", "MERCS_MUSIC_VOLUME"}) {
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
}
