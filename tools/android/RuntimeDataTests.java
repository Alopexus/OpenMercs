package com.openmercs.review.gl1;

import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.stream.Stream;

public final class RuntimeDataTests {
    // Written by tools/release/settings.py.
    private static final int PROTOCOL = 33, RULES = 150;
    private interface Check { void run() throws IOException; }
    private static int passed;
    private static void ok(boolean condition) {
        if (!condition) throw new AssertionError("Failed check "+(passed+1));
        passed++;
    }
    private static void rejects(Check action) throws IOException {
        try { action.run(); }
        catch (IOException expected) { passed++; return; }
        throw new AssertionError("Unexpected success "+(passed+1));
    }
    private static void add(File root, RuntimeData data, Media media, String path, byte[] contents)
            throws IOException {
        media.copy(media.destination(path),new ByteArrayInputStream(contents),contents.length,-1,4096);
        data.accept(root,path);
    }
    private static void staged(File root) throws IOException {
        RuntimeData data = new RuntimeData();
        Media media = new Media(root,n->{});
        try (Stream<Path> files = Files.walk(root.toPath())) {
            Iterator<Path> iterator = files.iterator();
            while (iterator.hasNext()) {
                Path p = iterator.next();
                if (Files.isSymbolicLink(p)) throw new IOException("Link in runtime");
                if (!Files.isRegularFile(p)) continue;
                String name = root.toPath().relativize(p).toString().replace(File.separatorChar,'/');
                if ("OpenMercs.apk".equals(name) || "version.txt".equals(name)) continue;
                media.destination(name);
                data.accept(root,name);
            }
        }
        ok(data.validate());
        System.out.println("Runtime paths and ASTC headers accepted: "+media.entries+" files");
    }

    public static void main(String[] args) throws Exception {
        RuntimeData.compatibility(PROTOCOL,RULES,"previous-healthy");
        rejects(()->RuntimeData.compatibility(PROTOCOL-1,RULES,"previous-healthy"));
        rejects(()->RuntimeData.compatibility(PROTOCOL,RULES-1,"previous-healthy"));
        rejects(()->RuntimeData.compatibility(PROTOCOL,RULES,"none"));
        File files = Files.createTempDirectory("test-app").toFile();
        try {
            File root = Files.createTempDirectory(files.toPath(),"media-").toFile();
            String path = root.getAbsolutePath(), version = "1.0.0", build = "1234567890";
            int code = 1000002;
            RuntimeData data = new RuntimeData();
            Media media = new Media(root,n->{});
            byte[] fixture = {1,2,3};
            ok(!data.finish(root,version,code,build));
            ok(!RuntimeData.current(files,path,version,code,build));
            rejects(()->media.destination("remake/../data"));
            rejects(()->media.destination("/shell-environments/a"));
            rejects(()->new RuntimeData().accept(root,"texture-cache-bc7/invalid"));
            rejects(()->new RuntimeData().accept(root,"world-packages/40-root/pkg/model.glb"));
            rejects(()->new RuntimeData().accept(root,"texture-cache-astc/test.astcz"));
            for (String p : new String[]{"licences/COPYING","licences/NOTICE.txt","sounds/fx.wav",
                    "remake/m/model.glb","ia-sheets/snow/m/model.glb","shell-music/01 menu.opus",
                    "soundtrack/19 Götterdämmerung (pilot's mix).opus","texture-cache-astc/traced.json"})
                add(root,data,media,p,fixture);
            rejects(data::validate);
            for (String room : new String[]{"mechbay","spaceport","office","dropship"})
                add(root,data,media,"shell-environments/"+room+"/runtime/scene.json",fixture);
            for (int i=1; i<=39; i++) {
                String name = String.format(Locale.ROOT,"world-packages/%02d-root/pkg/",i);
                add(root,data,media,name+"model.glb",fixture);
                add(root,data,media,name+"remake.json",fixture);
            }
            for (int i=0; i<281; i++) {
                if (i==280) rejects(data::validate);
                String key = String.format(Locale.ROOT,"%032x",i);
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                try (DataOutputStream out = new DataOutputStream(bytes)) {
                    out.write(new byte[]{'M','A','S','T','C',0,0,1});
                    for (int dim : new int[]{4,4,1}) out.writeInt(Integer.reverseBytes(dim));
                    out.write(Trust.raw(key));
                    out.writeLong(Long.reverseBytes(16));
                    out.write(new byte[]{99,96,64,5,0});
                }
                String name = "texture-cache-astc/"+key+".astcz";
                if (i==0) {
                    byte[] invalid = bytes.toByteArray();
                    invalid[20]=1;
                    File wrong = new File(root,name);
                    Files.createDirectories(wrong.toPath().getParent());
                    Files.write(wrong.toPath(),invalid);
                    rejects(()->new RuntimeData().accept(root,name));
                    Files.delete(wrong.toPath());
                }
                add(root,data,media,name,bytes.toByteArray());
            }
            rejects(data::validate);
            String[] rooms = {"office","dropship","spaceport","mechbay"};
            int[] counts = {37,23,36,33};
            byte[] sidecar = Arrays.copyOf(new byte[]{'M','L','A','S','T','C',0,1},66);
            for (int room=0; room<rooms.length; room++) {
                for (int map=0; map<counts[room]; map++) {
                    String file = "shell-environments/"+rooms[room]+"/runtime/"+map+".rgba16fz";
                    add(root,data,media,file,fixture);
                    if (room==3 && map==32) rejects(data::validate);
                    add(root,data,media,file+".astcz",sidecar);
                }
            }
            ok(!RuntimeData.current(files,path,version,code,build));
            ok(data.finish(root,version,code,build));
            ok(RuntimeData.current(files,path,version,code,build));
            ok(!RuntimeData.current(files,path,version,code+1,build));
            ok(!RuntimeData.current(files,path,version,code,"9876543210"));
            ok(!RuntimeData.current(files,path,"1.0.1",code,build));
            ok(!RuntimeData.current(files.getParentFile(),path,version,code,build));
            ok(!RuntimeData.current(files,null,version,code,build));
            Files.delete(root.toPath().resolve("shell-environments/office/runtime/scene.json"));
            ok(!RuntimeData.current(files,path,version,code,build));
        } finally { Media.discard(files); }
        if (args.length==1) staged(new File(args[0]));
        System.out.println(passed+" Android runtime data checks passed");
    }
}
