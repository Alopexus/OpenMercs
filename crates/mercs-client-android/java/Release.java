package com.openmercs.review.gl1;

import android.content.*;
import android.content.pm.*;
import android.app.PendingIntent;
import android.os.Build;
import org.json.*;

import java.io.*;
import java.nio.file.*;
import java.security.MessageDigest;
import java.util.*;

final class Release {
    private static final String TARGET = "android-arm64";
    private final Context context;
    private final Media.Progress progress;
    private long bytes;
    private final byte[] buffer = new byte[65536];
    private final File cache;
    private final Map<String,Media.Source> sources;
    String version;
    String build;
    int code;
    File apk, data;
    String summary;

    Release(Context context, Media.Progress progress, Map<String,Media.Source> sources) {
        this.context = context;
        this.progress = progress;
        this.sources = sources;
        cache = new File(context.getCacheDir(), "packs");
    }

    static void require(boolean ok) throws IOException {
        if (!ok) throw new IOException("Release incompatible, incomplete or damaged");
    }

    private InputStream source(String name) throws IOException {
        if (!sources.containsKey(name)) throw new IOException("Missing " + name);
        return sources.get(name).open();
    }

    private byte[] read(String name, int max) throws IOException {
        try (InputStream in = source(name)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            for (int n; (n=in.read(buffer)) != -1;) {
                require(out.size() + n <= max);
                out.write(buffer, 0, n);
            }
            return out.toByteArray();
        }
    }

    private boolean transfer(InputStream in, JSONObject file, OutputStream out,
                             MessageDigest all, boolean exact) throws Exception {
        long left = file.getLong("size");
        require(left >= 0 && left <= 1_900_000_000L);
        MessageDigest sha = MessageDigest.getInstance("SHA-256");
        while (left > 0) {
            int n = in.read(buffer, 0, (int)Math.min(left, buffer.length));
            if (n < 0) return false;
            left -= n;
            progress.update(bytes += n);
            sha.update(buffer, 0, n);
            if (out != null) out.write(buffer, 0, n);
            if (all != null) all.update(buffer, 0, n);
        }
        return (!exact || in.read() == -1) && Trust.hex(sha.digest()).equals(file.getString("sha256"));
    }

    private File part(JSONObject part, int index) throws Exception {
        String name = String.format(Locale.ROOT, "%s-%04d.pack", TARGET, index);
        require(name.equals(part.getString("name")));
        String digest = part.getString("sha256");
        require(digest.matches("[a-f0-9]{64}"));
        File piece = new File(cache, digest);
        if (piece.isFile()) {
            try (InputStream in = new FileInputStream(piece)) {
                if (transfer(in, part, null, null, true)) return piece;
            }
        }
        try (InputStream in = source(name); OutputStream out = new FileOutputStream(piece)) {
            require(transfer(in, part, out, null, true));
        }
        return piece;
    }

    void stage(File root) throws Exception {
        require(Config.APPLICATION_ID.equals(context.getPackageName()));
        byte[] bytes = read(TARGET+".json", 16<<20);
        String id = Trust.verify(Config.KEYS, bytes, read(TARGET+".sig", 64));
        JSONObject m = new JSONObject(new String(bytes, "UTF-8"));
        version = m.getString("version");
        code = m.getInt("sequence");
        int change = Trust.compare(version, Config.VERSION);
        if ("stable".equals(Config.CHANNEL)) {
            require("com.openmercs.game".equals(Config.APPLICATION_ID) && !version.contains("-"));
        }
        String rev = m.getString("revision");
        build = m.getString("build");
        RuntimeData.compatibility(m.getInt("protocol"),m.getInt("rules"),m.getString("rollback"));
        require(m.getInt("schema")==1 && TARGET.equals(m.getString("target"))
                && Config.CHANNEL.equals(m.getString("channel")) && id.equals(m.getString("key_id"))
                && rev.matches("[a-f0-9]{40}") && rev.startsWith(build)
                && build.length()==10 && m.getInt("sdk")==1 && m.getInt("master")==1
                && Trust.compare(m.getString("minimum_launcher"), Config.VERSION)<=0
                && ((change>0 && code>Config.CODE) || (change==0 && code==Config.CODE
                    && Config.BUILD.equals(build))));
        JSONArray parts = m.getJSONArray("parts"), files = m.getJSONArray("files");
        require(parts.length()>0 && parts.length()<=64 && files.length()<=60000);
        long size = 0;
        for (int i=0; i<parts.length(); i++) {
            long n = parts.getJSONObject(i).getLong("size");
            require(n>0 && n<=1_900_000_000L);
            size += n;
        }
        Files.createDirectories(cache.toPath());
        if (size>8_000_000_000L || root.getUsableSpace()<size+128*Media.MIB)
            throw new IOException("Insufficient space for staged release");
        List<File> verified = new ArrayList<>();
        for (int i=0; i<parts.length(); i++) verified.add(part(parts.getJSONObject(i),i));
        if (root.getUsableSpace()<size+128*Media.MIB)
            throw new IOException("Insufficient space after caching release parts");
        MessageDigest all = MessageDigest.getInstance("SHA-256");
        Media media = new Media(root, progress);
        RuntimeData runtime = new RuntimeData();
        Vector<InputStream> streams = new Vector<>();
        try {
            for (File f : verified) streams.add(new FileInputStream(f));
            try (InputStream in = new SequenceInputStream(streams.elements())) {
                for (int i=0; i<files.length(); i++) {
                    JSONObject entry = files.getJSONObject(i);
                    String path = entry.getString("path");
                    File dst = media.destination(path);
                    if (path.equals("OpenMercs.apk")) apk = dst;
                    Files.createDirectories(dst.getParentFile().toPath());
                    try (OutputStream out = Files.newOutputStream(dst.toPath(), StandardOpenOption.CREATE_NEW)) {
                        require(transfer(in, entry, out, all, false));
                    }
                    if (!path.equals("OpenMercs.apk") && !path.equals("version.txt"))
                        runtime.accept(root,path);
                }
                require(in.read()==-1 && Trust.hex(all.digest()).equals(m.getString("content")));
            }
        } finally {
            for (InputStream stream : streams) stream.close();
        }
        require(apk!=null && new File(root,"version.txt").length()==version.length()
            && version.equals(new String(Files.readAllBytes(new File(root,"version.txt").toPath()),"UTF-8")));
        checkIdentity();
        if (runtime.finish(root,version,code,build)) data = root;
        else require("local".equals(Config.CHANNEL));
        summary = version+"  /  "+size/Media.MIB+" MiB\nProtocol "+m.getInt("protocol")
                +"   Rules "+m.getInt("rules")+"\nBuild "+m.getString("build");
        Media.discard(cache);
    }

    private void checkIdentity() throws Exception {
        PackageManager pm = context.getPackageManager();
        PackageInfo old = pm.getPackageInfo(context.getPackageName(), PackageManager.GET_SIGNATURES);
        PackageInfo next = pm.getPackageArchiveInfo(apk.getAbsolutePath(), PackageManager.GET_SIGNATURES);
        require(next!=null && Config.APPLICATION_ID.equals(next.packageName)
                && next.packageName.equals(old.packageName) && next.versionCode==code
                && version.equals(next.versionName) && old.signatures!=null && old.signatures.length==1
                && Arrays.equals(old.signatures,next.signatures));
    }

    void install() throws Exception {
        require(code > Config.CODE);
        checkIdentity();
        PackageInstaller pi = context.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(
                PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(context.getPackageName());
        if (Build.VERSION.SDK_INT>=31)
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED);
        int session = pi.createSession(params);
        try (PackageInstaller.Session s = pi.openSession(session)) {
            try (InputStream in = new FileInputStream(apk);
                 OutputStream out = s.openWrite("base.apk", 0, apk.length())) {
                for (int n; (n=in.read(buffer))!=-1;) out.write(buffer,0,n);
                s.fsync(out);
            }
            PendingIntent result = PendingIntent.getActivity(context, session,
                new Intent(context, InstallResult.class).putExtra("code",code).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT>=31 ? PendingIntent.FLAG_MUTABLE : 0));
            s.commit(result.getIntentSender());
        } catch (Exception e) {
            pi.abandonSession(session);
            throw e;
        }
    }
}
