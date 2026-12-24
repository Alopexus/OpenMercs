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

    // Whether a notice tells of a failure, for its colour and the way to a report.
    static boolean failed(String notice) {
        for (String sign : new String[]{"Stopped","interrupted","unexpectedly","unavailable",
                "OpenMercs cannot use","The game is ","There is not enough room"})
            if (notice.contains(sign)) return true;
        return false;
    }

    static String problem(String message) {
        if (message==null || message.isEmpty()) return "Stopped. Choose the source again.";
        switch (message) {
            // The computer's words where both take the same thing
            // (mercs-launcher's trouble.rs, docs/guides/finding-your-game.md).
            case "Missing MW2.PRJ":
                return "The game is not in here. OpenMercs looked inside and found no copy of MechWarrior 2: Mercenaries. Choose the folder the game is in, or a ZIP of it.";
            case "Invalid MW2.PRJ":
                return "OpenMercs cannot use this copy of Mercenaries. It is not the Titanium Edition of 1998, or some of its files were changed. Choose the Titanium Edition's folder, or a ZIP of it.";
            case "Two copies of the game":
                return "The game is in here more than once. A CD holds it twice. Let OpenMercs on a computer read the CD, then copy the folder it made to the phone.";
            case "Not a ZIP":
                return "OpenMercs cannot use this file. It is not a ZIP. For a disc image, a 7z or a RAR, let OpenMercs on a computer read it, then copy the folder it made to the phone.";
            case "File too large or storage full":
                return "There is not enough room on this phone, or the file is too large. Free some space, then try again.";
            case "Cancelled":
                return "Cancelled. Your original files are unchanged.";
            default: return "Stopped. "+message;
        }
    }
}
