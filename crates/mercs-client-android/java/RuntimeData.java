package com.openmercs.review.gl1;

import java.io.*;
import java.nio.file.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.regex.Pattern;

/** Release.stage verifies the signed file bytes before this layout check.
 * The completion record stays in private storage and is never an import input. */
final class RuntimeData {
    private static final String READY = ".openmercs-data";
    private static final String TEXTURES = "texture-cache-astc/";
    private static final String[] ROOMS = {"office", "mechbay", "dropship", "spaceport"};
    // Eligible static maps in the four reviewed SC15 scenes. Dynamic screens and
    // eleven single-pixel maps keep their original files only.
    private static final int[] ROOM_MAPS = {37, 33, 23, 36};
    private static final Pattern MAP = Pattern.compile("texture-cache-astc/[0-9a-f]{32}\\.astcz");
    private static final Pattern WORLD = Pattern.compile(
        "world-packages/(0[1-9]|[12][0-9]|3[0-9])-root/[^/]+/(model\\.glb|remake\\.json|sheet-lod\\.(json|bin))");
    private final Set<String> paths = new HashSet<>();
    private final Set<String> worldRoots = new HashSet<>();
    private final int[] roomMaps = new int[ROOMS.length];
    private int textures;

    private static void require(boolean valid) throws IOException {
        if (!valid) throw new IOException("Remade data is incomplete or incompatible");
    }

    // The tree's own protocol (mercs-net) and ruleset (mercs-campaign); the
    // release gate (tools/release/gate.py) holds this line to them.
    static void compatibility(int protocol, int rules, String rollback) throws IOException {
        require(protocol == 33 && rules == 159 && "previous-healthy".equals(rollback));
    }

    // Called for regular files already checked for safe names by Media.destination.
    void accept(File root, String path) throws IOException {
        require(paths.add(path));
        if (path.startsWith(TEXTURES)) {
            if (path.equals(TEXTURES+"traced.json")) return;
            require(MAP.matcher(path).matches());
            // The runtime's packed ASTC header names the recipe key at byte 20.
            byte[] magic = new byte[8], key = new byte[16];
            try (DataInputStream in = new DataInputStream(new FileInputStream(new File(root,path)))) {
                in.readFully(magic);
                require(Arrays.equals(magic, new byte[]{'M','A','S','T','C',0,0,1}));
                in.readInt(); in.readInt(); in.readInt();
                in.readFully(key);
                require(path.equals(TEXTURES + Trust.hex(key) + ".astcz"));
                require(in.readLong()!=0 && in.read()!=-1);
            }
            textures++;
        } else if (path.startsWith("world-packages/")) {
            require(WORLD.matcher(path).matches());
            if (path.endsWith("/model.glb")) worldRoots.add(path.split("/")[1]);
        } else if (path.startsWith("shell-environments/") && path.endsWith(".astcz")) {
            int room = Arrays.asList(ROOMS).indexOf(path.split("/")[1]);
            require(room>=0 && path.startsWith("shell-environments/"+ROOMS[room]+"/runtime/"));
            File sidecar = new File(root,path);
            require(sidecar.length()>65);
            byte[] magic = new byte[8];
            try (DataInputStream in = new DataInputStream(new FileInputStream(sidecar))) {
                in.readFully(magic);
                require(Arrays.equals(magic,new byte[]{'M','L','A','S','T','C',0,1}));
            }
            roomMaps[room]++;
        } else {
            require(path.matches("(remake|shell-music|shell-environments|sounds|soundtrack|licences|ia-sheets)/.+"));
        }
    }

    private static String scene(String room) {
        return "shell-environments/"+room+"/runtime/scene.json";
    }

    private static byte[] marker(String version, int code, String build) {
        return (version+"\n"+code+"\n"+build+"\n").getBytes(StandardCharsets.UTF_8);
    }

    boolean validate() throws IOException {
        if (paths.isEmpty()) return false; // APK-only review fixture.
        require(textures==281 && worldRoots.size()==39 && paths.contains(TEXTURES+"traced.json"));
        require(Arrays.equals(roomMaps,ROOM_MAPS));
        for (String room : ROOMS) require(paths.contains(scene(room)));
        for (String prefix : new String[]{"remake/", "sounds/", "shell-music/", "soundtrack/", "ia-sheets/"})
            require(paths.stream().anyMatch(p -> p.startsWith(prefix)));
        require(paths.contains("licences/COPYING") && paths.contains("licences/NOTICE.txt"));
        for (String p : paths) {
            if (p.endsWith("/model.glb") && p.startsWith("world-packages/"))
                require(paths.contains(p.substring(0,p.lastIndexOf('/')+1)+"remake.json"));
            if (p.endsWith(".astcz") && p.startsWith("shell-environments/"))
                require(paths.contains(p.substring(0,p.length()-6)));
        }
        return true;
    }

    boolean finish(File root, String version, int code, String build) throws IOException {
        if (!validate()) return false;
        Files.write(new File(root,READY).toPath(),marker(version,code,build),StandardOpenOption.CREATE_NEW);
        return true;
    }

    // Never attach a stale update or a previous build's assets to this executable.
    static boolean current(File files, String path, String version, int code, String build) {
        if (path==null || path.isEmpty()) return false;
        try {
            File root = new File(path);
            if (!root.isAbsolute() || !root.getName().startsWith("media-")
                    || !files.equals(root.getParentFile()) || Files.isSymbolicLink(root.toPath())
                    || !files.getCanonicalFile().equals(root.getCanonicalFile().getParentFile())) return false;
            File ready = new File(root,READY);
            byte[] expected = marker(version,code,build);
            if (ready.length()!=expected.length || !Arrays.equals(expected,Files.readAllBytes(ready.toPath())))
                return false;
            for (String room : ROOMS) if (!new File(root,scene(room)).isFile()) return false;
            return new File(root,TEXTURES+"traced.json").isFile()
                && new File(root,"world-packages/39-root").isDirectory()
                && new File(root,"remake").isDirectory();
        } catch (IOException | SecurityException e) {
            return false;
        }
    }
}
