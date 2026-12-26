package com.shamelessabyss.demiurge;
import android.graphics.Insets;
import android.os.Build;
import android.view.DisplayCutout;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;

public final class SafeAreaTest {
    private static void check(boolean value) {
        if (!value) throw new AssertionError();
    }
    private static void checkPadding(View v, int l, int t, int r, int b) {
        check(v.getPaddingLeft() == l && v.getPaddingTop() == t
                && v.getPaddingRight() == r && v.getPaddingBottom() == b);
    }
    public static void main(String[] args) {
        for (int sdk : new int[] {26, 28, 29, 30, 35}) {
            Build.VERSION.SDK_INT = sdk;
            View root = new View();
            Window window = new Window();
            window.getDecorView().setSystemUiVisibility(8);
            WorldSafeArea.manage(window, root);
            if (sdk >= 30) check(!window.fits);
            else check(window.getDecorView().getSystemUiVisibility() == 15);

            WindowInsets portrait = new WindowInsets(new Insets(0, 30, 0, 72),
                    new Insets(0, 30, 0, 0), null);
            check(root.dispatch(portrait) == WindowInsets.CONSUMED);
            checkPadding(root, 0, 30, 0, 72);
            root.dispatch(portrait);
            check(root.layoutChanges == 1);

            DisplayCutout sideCutout = new DisplayCutout(new Insets(48, 0, 0, 0));
            WindowInsets wide = new WindowInsets(new Insets(0, 21, 68, 0),
                    new Insets(0, 21, 68, 0), sideCutout);
            root.dispatch(wide);
            checkPadding(root, sdk >= 28 ? 48 : 0, 21, 68, 0);
            check(root.layoutChanges == 2);
            root.dispatch(portrait);
            checkPadding(root, 0, 30, 0, 72);
            check(root.layoutChanges == 3);
        }
        System.out.println("PASS stable bars, cutout, rotation/resize and duplicate dispatch across API 26-35");
    }
}
