package android.content;
import java.io.File;
public class Context {
 private final File dir;
 public Context(File f) {dir=f;}
 public Context getApplicationContext(){return this;}
 public File getFilesDir(){return dir;}
}
