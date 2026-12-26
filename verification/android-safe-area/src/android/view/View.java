package android.view;
public final class View {
    public static final int SYSTEM_UI_FLAG_LAYOUT_STABLE = 1;
    public static final int SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN = 2;
    public static final int SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION = 4;
    public interface OnApplyWindowInsetsListener {
        WindowInsets onApplyWindowInsets(View view, WindowInsets insets);
    }
    private OnApplyWindowInsetsListener listener;
    private int flags, left, top, right, bottom;
    public int layoutChanges;
    public void setSystemUiVisibility(int value) { flags = value; }
    public int getSystemUiVisibility() { return flags; }
    public void setOnApplyWindowInsetsListener(OnApplyWindowInsetsListener callback) { listener = callback; }
    public WindowInsets dispatch(WindowInsets insets) { return listener.onApplyWindowInsets(this, insets); }
    public void setBackgroundColor(int c) {}
    public void setPadding(int l, int t, int r, int b) {
        left = l; top = t; right = r; bottom = b; ++layoutChanges;
    }
    public int getPaddingLeft() { return left; }
    public int getPaddingTop() { return top; }
    public int getPaddingRight() { return right; }
    public int getPaddingBottom() { return bottom; }
}
