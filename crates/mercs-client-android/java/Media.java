package com.openmercs.review.gl1;

import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.zip.*;

// All destinations are below a new, app-private directory. No archive permissions,
// links, absolute paths or document IDs become filesystem metadata.
final class Media {
    interface Progress { void update(long bytes) throws IOException; }
    interface Source { InputStream open() throws IOException; }
    static final long MIB = 1L << 20;
    private final Set<String> paths = new HashSet<>();
    private final File root;
    private final Progress progress;
    long total;
    int entries;
    final byte[] buf = new byte[65536];

    Media(File root, Progress progress) {
        this.root = root;
        this.progress = progress;
    }

    static void segment(String name) throws IOException {
        if (name == null || name.isEmpty() || name.equals(".") || name.equals("..")
                || name.length() > 240 || name.matches("(?s).*[\\\\/:\\p{Cntrl}].*"))
            throw new IOException("Unsafe file name");
    }

    File destination(String path) throws IOException {
        String[] pieces = path.split("/", -1);
        if (++entries > 60000 || pieces.length > 18 || path.length() > 1024)
            throw new IOException("Too many files or too many folders");
        for (String piece : pieces) segment(piece);
        if (!paths.add(path.toLowerCase(Locale.ROOT))) throw new IOException("Duplicate file");
        return new File(root, path);
    }

    void copy(File target, InputStream in, long size, long crc, long max) throws IOException {
        if (size > max || size > targetSpace()) throw new IOException("File too large or storage full");
        Files.createDirectories(target.getParentFile().toPath());
        CRC32 check = new CRC32();
        long count = 0;
        try (OutputStream out = Files.newOutputStream(target.toPath(), StandardOpenOption.CREATE_NEW)) {
            for (int n; (n = in.read(buf)) != -1;) {
                count += n;
                total += n;
                if (count > max || total > 4096 * MIB || (size >= 0 && count > size))
                    throw new IOException("Import exceeds limit");
                progress.update(total);
                out.write(buf, 0, n);
                check.update(buf, 0, n);
            }
        }
        if ((size >= 0 && count != size) || (crc >= 0 && check.getValue() != crc))
            throw new IOException("Incomplete or damaged file");
    }

    private long targetSpace() { return root.getUsableSpace() - 64*MIB; }

    private static ZipFile opened(File zip) throws IOException {
        try { return new ZipFile(zip); }
        catch (ZipException e) { throw new IOException("Not a ZIP"); }
    }

    void unpack(File zip) throws IOException {
        try (ZipFile archive = opened(zip)) {
            Enumeration<? extends ZipEntry> files = archive.entries();
            while (files.hasMoreElements()) {
                ZipEntry e = files.nextElement();
                String name = e.getName();
                File dest = destination(e.isDirectory() ? name.substring(0, name.length()-1) : name);
                if (e.isDirectory()) {
                    Files.createDirectories(dest.toPath());
                } else {
                    if (e.getSize() < 0 || e.getCrc() < 0) throw new IOException("Missing ZIP metadata");
                    try (InputStream in = archive.getInputStream(e)) {
                        copy(dest, in, e.getSize(), e.getCrc(), 256*MIB);
                    }
                }
            }
        }
    }

    static File locate(File root, boolean music) throws IOException {
        File match = null;
        try (java.util.stream.Stream<Path> files = Files.walk(root.toPath())) {
            Iterator<Path> paths = files.iterator();
            while (paths.hasNext()) {
                File f = paths.next().toFile();
                if (!f.isFile()) continue;
                String name = f.getName().toLowerCase(Locale.ROOT);
                if (music ? name.matches(".*\\.(ogg|oga|flac|mp3|wav|wave|opus)") : name.equals("mw2.prj")) {
                    File candidate = music ? f.getParentFile() : f;
                    if (match != null && !match.equals(candidate)) throw new IOException(music ? "Choose just one folder" : "Two copies of the game");
                    match = candidate;
                }
            }
        }
        if (match == null) throw new IOException(music ? "No audio tracks" : "Missing MW2.PRJ");
        return match;
    }

    static void discard(File root) throws IOException {
        if (root.isDirectory()) {
            File[] children = root.listFiles();
            if (children == null) throw new IOException("Cannot clean up temporary copy");
            for (File child : children) discard(child);
        }
        Files.deleteIfExists(root.toPath());
    }
}
