package android.view;
import android.graphics.Insets;
public final class DisplayCutout {
    private final Insets edges;
    public DisplayCutout(Insets insets) { edges = insets; }
    public int getSafeInsetLeft() { return edges.left; }
    public int getSafeInsetTop() { return edges.top; }
    public int getSafeInsetRight() { return edges.right; }
    public int getSafeInsetBottom() { return edges.bottom; }
}
