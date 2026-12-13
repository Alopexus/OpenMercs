package com.openmercs.review.gl1;

import android.app.Activity;
import android.content.*;
import android.content.pm.PackageInstaller;
import android.os.Bundle;
import android.widget.Toast;

public final class InstallResult extends Activity {
    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent result = getIntent();
        int status = result.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent prompt = result.getParcelableExtra(Intent.EXTRA_INTENT);
            if (prompt != null) startActivity(prompt);
        } else {
            if (status != PackageInstaller.STATUS_SUCCESS)
                getSharedPreferences("launcher", MODE_PRIVATE).edit()
                    .remove("pending"+result.getIntExtra("code",0)).commit();
            Toast.makeText(this, status == PackageInstaller.STATUS_SUCCESS ?
                "Installed. Open OpenMercs Review." : "Update declined or failed. Your previous files remain.",
                Toast.LENGTH_LONG).show();
        }
        finish();
    }
}
