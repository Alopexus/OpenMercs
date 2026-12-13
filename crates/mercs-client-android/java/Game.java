package com.openmercs.review.gl1;

import android.app.NativeActivity;
import android.os.Bundle;
import android.system.Os;

public final class Game extends NativeActivity {
    @Override protected void onCreate(Bundle state) {
        try {
            for (String key : new String[]{"MERCS_PRJ", "MERCS_ORIGINAL_MUSIC", "MERCS_QUALITY",
                                           "MERCS_ANDROID_BUNDLE", "MERCS_MUSIC_VOLUME"}) {
                String value = getIntent().getStringExtra(key);
                if (value != null) Os.setenv(key, value, true);
            }
        } catch (android.system.ErrnoException e) {
            throw new IllegalStateException(e);
        }
        super.onCreate(state);
    }
}
