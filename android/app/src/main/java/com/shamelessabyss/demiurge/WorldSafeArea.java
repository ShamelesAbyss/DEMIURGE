package com.shamelessabyss.demiurge;

import android.graphics.Insets;
import android.os.Build;
import android.view.DisplayCutout;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;

/** One owner for window geometry: the host root, not the Vulkan surface or touch mapping. */
final class WorldSafeArea {
    private WorldSafeArea() {}

    @SuppressWarnings("deprecation") // API 26-29 dispatches the legacy inset fields.
    static void manage(Window window, View root) {
        // Take ownership of fitting once on both sides of API 30. Padding a root
        // already fitted by the decor would count its system bars twice.
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false);
        } else {
            View decor = window.getDecorView();
            decor.setSystemUiVisibility(decor.getSystemUiVisibility()
                    | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
        root.setBackgroundColor(0xff12151a);
        root.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View view, WindowInsets insets) {
                if (Build.VERSION.SDK_INT >= 30) {
                    Insets safe = insets.getInsetsIgnoringVisibility(
                            WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                    apply(view, safe.left, safe.top, safe.right, safe.bottom);
                    return WindowInsets.CONSUMED;
                }

                int left = Math.max(insets.getStableInsetLeft(), insets.getSystemWindowInsetLeft());
                int top = Math.max(insets.getStableInsetTop(), insets.getSystemWindowInsetTop());
                int right = Math.max(insets.getStableInsetRight(), insets.getSystemWindowInsetRight());
                int bottom = Math.max(insets.getStableInsetBottom(), insets.getSystemWindowInsetBottom());
                if (Build.VERSION.SDK_INT >= 28) {
                    DisplayCutout cutout = insets.getDisplayCutout();
                    if (cutout != null) {
                        left = Math.max(left, cutout.getSafeInsetLeft());
                        top = Math.max(top, cutout.getSafeInsetTop());
                        right = Math.max(right, cutout.getSafeInsetRight());
                        bottom = Math.max(bottom, cutout.getSafeInsetBottom());
                    }
                    insets = insets.consumeDisplayCutout();
                }
                apply(view, left, top, right, bottom);
                return insets.consumeSystemWindowInsets().consumeStableInsets();
            }
        });
    }

    private static void apply(View root, int left, int top, int right, int bottom) {
        // SurfaceHolder callbacks use the resulting local SurfaceView size.
        // No requestLayout/surface churn for duplicate inset dispatches, and
        // a new rotation or fold replaces, rather than adds to, the old edges.
        if (root.getPaddingLeft() != left || root.getPaddingTop() != top
                || root.getPaddingRight() != right || root.getPaddingBottom() != bottom) {
            root.setPadding(left, top, right, bottom);
        }
    }
}
