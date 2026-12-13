package com.openmercs.review.gl1;

// Logical dimensions in dp, after system bars and display cutouts.
final class LauncherLayout {
    static final int RAIL=200, TOUCH=48, PLAY=56, GAP=8;
    final boolean rail, split, grid;
    final int padding, content, hero, playWidth;

    LauncherLayout(boolean landscape, int width, int left, int right, float fontScale) {
        int safe=Math.max(0,width-left-right);
        rail=landscape && safe>=580;
        padding=safe>=360?24:16;
        content=Math.max(0,safe-(rail?RAIL:0)-2*padding);
        hero=rail?200:260;
        grid=rail && content>=Math.round(400*fontScale);
        split=rail && fontScale<=1.5f && content>=Math.round(440*fontScale);
        playWidth=split?200:content;
    }

    int columns(int count, float scale) {
        return Math.max(1,Math.min(count,(content+GAP)/(Math.round(84*Math.max(1,scale))+GAP)));
    }

    static int initialPage(boolean chosen, boolean interrupted) {
        return !chosen && !interrupted ? 4 : 0;
    }

    static String problem(String message) {
        if (message==null || message.isEmpty()) return "Stopped. Choose the source again.";
        switch (message) {
            case "Missing MW2.PRJ":
                return "Choose the game folder or ZIP containing MW2.PRJ.";
            case "Invalid MW2.PRJ":
                return "MW2.PRJ could not be verified. Choose a complete installation of Mercenaries.";
            case "File too large or storage full":
                return "File too large or storage full. Check free space and choose a smaller source.";
            case "Cancelled":
                return "Cancelled. Your original files are unchanged.";
            default: return "Stopped. "+message;
        }
    }
}
