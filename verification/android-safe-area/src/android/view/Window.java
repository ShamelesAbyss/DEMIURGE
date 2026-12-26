package android.view;
public final class Window {
    private final View decor = new View();
    public boolean fits = true;
    public void setDecorFitsSystemWindows(boolean value) { fits = value; }
    public View getDecorView() { return decor; }
}
