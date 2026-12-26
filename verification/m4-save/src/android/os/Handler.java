package android.os;
import java.util.concurrent.*;
public class Handler {
 public static final BlockingQueue<Runnable> queue=new LinkedBlockingQueue<>();
 public Handler(Looper ignored){}
 public boolean post(Runnable r){return queue.add(r);}
}
