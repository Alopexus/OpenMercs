package com.openmercs.review.gl1;

import java.io.*;
import java.nio.file.*;
import java.security.*;
import java.util.zip.*;

public final class ReviewTests {
    private interface Check { void run() throws Exception; }
    private static int passed;
    private static void ok(boolean value) {
        if (!value) throw new AssertionError("Check "+(passed+1));
        passed++;
    }

    private static void reject(Check c) throws Exception {
        try { c.run(); }
        catch (IOException | GeneralSecurityException rejected) { passed++; return; }
        throw new AssertionError("Unexpected success at "+(passed+1));
    }

    private static void zip(File zip, String... paths) throws Exception {
        try (ZipOutputStream out = new ZipOutputStream(new FileOutputStream(zip))) {
            for (String name : paths) {
                out.putNextEntry(new ZipEntry(name));
                out.write(new byte[1234]);
                out.closeEntry();
            }
        }
    }

    private static Media folder(File root) throws Exception {
        return new Media(Files.createTempDirectory(root.toPath(),"new").toFile(), n->{});
    }

    public static void main(String[] args) throws Exception {
        File root = Files.createTempDirectory("OpenMercs rehearsal ").toFile();
        try {
            File zip = new File(root,"fixture.zip");
            File copy = new File(root,"private");
            ok(copy.mkdir());
            zip(zip,"日本語/Mw2.prj","日本語/SMK/a.smk","日本語/02.ogg");
            Media valid = new Media(copy,n->{});
            valid.unpack(zip);
            ok(Media.locate(copy,false).length()==1234);
            ok(Media.locate(copy,true).getName().equals("日本語"));
            ok(valid.total==3702);
            for (String path : new String[]{"../out", "bad/../out", "/etc", "d:/bad", "dir\\file",
                                              "bad//file", ".", "dir/./file", "bad\nfile"}) {
                zip(zip,path);
                reject(()->folder(root).unpack(zip));
            }
            zip(zip,"MW2.PRJ","mw2.prj");
            reject(()->folder(root).unpack(zip));
            zip(zip,"good");
            try (RandomAccessFile f = new RandomAccessFile(zip,"rw")) { f.setLength(12); }
            reject(()->folder(root).unpack(zip));
            reject(()->valid.copy(new File(copy,"bad-crc"),new ByteArrayInputStream(new byte[2]),2,0,15));
            reject(()->valid.copy(new File(copy,"short"),new ByteArrayInputStream(new byte[2]),3,-1,15));
            reject(()->valid.copy(new File(copy,"oversize"),new ByteArrayInputStream(new byte[2]),-1,-1,1));
            reject(()->valid.destination("1/2/3/4/5/6/7/8/9/10/11/12/13/14/15/16/17/18/19"));
            reject(()->Media.locate(new File(copy,"日本語/SMK"),false));
            Files.write(new File(copy,"second.prj").toPath(),new byte[1]);
            Files.write(new File(copy,"MW2.PRJ").toPath(),new byte[1]);
            reject(()->Media.locate(copy,false));
            zip(zip,"safe");
            reject(()->new Media(root,n->{throw new IOException("cancel");}).unpack(zip));
            ok(Trust.compare("1.0.0-rc.1","1.0.0-rc.0")>0);
            ok(Trust.compare("1.0.0-rc.9","1.0.0-rc.10")<0);
            ok(Trust.compare("1.0.0","1.0.0-rc.10")>0);
            ok(Trust.compare("1.0.0","1.0.0")==0);
            reject(()->Trust.compare("1.0.0-rc.01","1.0.0"));
            KeyPairGenerator generator=KeyPairGenerator.getInstance("Ed25519");
            KeyPair key=generator.generateKeyPair();
            String hex=Trust.hex(key.getPublic().getEncoded());
            String raw=hex.substring(hex.length()-64);
            String wrong=Trust.hex(generator.generateKeyPair().getPublic().getEncoded()).substring(hex.length()-64);
            Signature s=Signature.getInstance("Ed25519");
            s.initSign(key.getPrivate());
            byte[] data="test release".getBytes("UTF-8");
            s.update(data);
            byte[] signature=s.sign();
            ok(Trust.verify(wrong+","+raw,data,signature).equals(Trust.digest(Trust.raw(raw)).substring(0,16)));
            reject(()->Trust.verify(wrong,data,signature));
            data[0]^=1;
            reject(()->Trust.verify(raw,data,signature));
            reject(()->Trust.verify(raw,data,new byte[5]));
            if (args.length==2) {
                Path base=Paths.get(args[0]);
                String id=Trust.verify(args[1], Files.readAllBytes(base.resolve("android-arm64.json")),
                    Files.readAllBytes(base.resolve("android-arm64.sig")));
                ok(id.equals(Trust.digest(Trust.raw(args[1])).substring(0,16)));
            }
        } finally { Media.discard(root); }
        System.out.println(passed+" Android host checks passed");
    }
}
