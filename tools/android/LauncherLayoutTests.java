package com.openmercs.review.gl1;

// From the repository root with an isolated output directory on the host:
// javac -d <out> crates/mercs-client-android/java/LauncherLayout.java tools/android/LauncherLayoutTests.java
// java -cp <out> com.openmercs.review.gl1.LauncherLayoutTests
public final class LauncherLayoutTests {
    private static int passed;
    static void check(boolean value) {
        if (!value) throw new AssertionError("Layout check "+(passed+1));
        passed++;
    }
    public static void main(String[] args) {
        LauncherLayout wide=new LauncherLayout(true,960,0,0,1);
        check(wide.rail && wide.grid && wide.split && wide.content==712);
        check(wide.hero==200 && wide.playWidth==200);
        LauncherLayout tall=new LauncherLayout(false,440,0,0,1);
        check(!tall.rail && !tall.grid && !tall.split && tall.content==392);
        check(tall.hero==260 && tall.playWidth==392);
        check(new LauncherLayout(true,620,16,24,1).rail);
        check(!new LauncherLayout(true,620,17,24,1).rail);
        check(LauncherLayout.TOUCH>=48 && LauncherLayout.PLAY>=56);
        for(int width:new int[]{280,320,360,440,579,580,600,768,960,1280})
            for(float scale:new float[]{1,1.25f,1.5f,2})
                for(boolean landscape:new boolean[]{true,false}){
                    LauncherLayout l=new LauncherLayout(landscape,width,24,12,scale);
                    check(l.content+2*l.padding+(l.rail?200:0)+36==width);
                    check(l.playWidth>=152 && l.playWidth<=l.content);
                    int n=l.columns(6,scale);
                    check(n>=1 && n<=6 && (l.content-LauncherLayout.GAP*(n-1))/n>=48);
                    check(!l.grid || (l.content-8)/2>=196);
                    check(!l.split || (l.playWidth==200 && scale<=1.5f));
                }
        check(LauncherLayout.initialPage(false,false)==4);
        check(LauncherLayout.initialPage(true,false)==0);
        check(LauncherLayout.initialPage(false,true)==0);
        check(LauncherLayout.problem("Missing MW2.PRJ").contains("folder"));
        check(LauncherLayout.problem("Invalid MW2.PRJ").contains("Mercenaries"));
        check(LauncherLayout.problem("File too large or storage full").contains("not enough room"));
        for (String fault : new String[]{"Missing MW2.PRJ","Invalid MW2.PRJ","Two copies of the game","Not a ZIP",
                "File too large or storage full","Unsafe file name"})
            check(LauncherLayout.failed(LauncherLayout.problem(fault)));
        check(!LauncherLayout.failed("Validated private copy.") && !LauncherLayout.failed("Processed 12 MiB"));
        check(LauncherLayout.problem("Cancelled").contains("unchanged"));
        check(LauncherLayout.problem("Invalid signature").contains("Invalid signature"));
        System.out.println(passed+" Android launcher checks passed");
    }
}
