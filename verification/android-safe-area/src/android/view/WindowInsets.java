package android.view;
import android.graphics.Insets;
public final class WindowInsets {
    private final Insets stable, visible;
    private final DisplayCutout cutout;
    public static final WindowInsets CONSUMED = new WindowInsets(null, null, null);
    public static final class Type {
        public static int systemBars() { return 1; }
        public static int displayCutout() { return 2; }
    }
    public WindowInsets(Insets stable, Insets visible, DisplayCutout cutout) {
        this.stable = stable; this.visible = visible; this.cutout = cutout;
    }
    public Insets getInsetsIgnoringVisibility(int types) {
        if (types != 3) throw new AssertionError("missing cutout or bars");
        if (cutout == null) return stable;
        return new Insets(
                Math.max(stable.left, cutout.getSafeInsetLeft()),
                Math.max(stable.top, cutout.getSafeInsetTop()),
                Math.max(stable.right, cutout.getSafeInsetRight()),
                Math.max(stable.bottom, cutout.getSafeInsetBottom()));
    }
    public int getStableInsetLeft() { return stable.left; }
    public int getStableInsetTop() { return stable.top; }
    public int getStableInsetRight() { return stable.right; }
    public int getStableInsetBottom() { return stable.bottom; }
    public int getSystemWindowInsetLeft() { return visible.left; }
    public int getSystemWindowInsetTop() { return visible.top; }
    public int getSystemWindowInsetRight() { return visible.right; }
    public int getSystemWindowInsetBottom() { return visible.bottom; }
    public DisplayCutout getDisplayCutout() { return cutout; }
    public WindowInsets consumeSystemWindowInsets() { return this; }
    public WindowInsets consumeDisplayCutout() { return this; }
    public WindowInsets consumeStableInsets() { return CONSUMED; }
}
