package android.util;
import java.io.*;
import java.nio.file.*;
import java.util.concurrent.*;
public class AtomicFile {
 public static final CountDownLatch entered=new CountDownLatch(1);
 public static final CountDownLatch proceed=new CountDownLatch(1);
 public interface WritePolicy {
  void start(File file) throws IOException;
  default boolean commit(File file) { return true; }
  default void read(File file) throws IOException {}
 }
 public static volatile WritePolicy writePolicy;
 private final File base,temp;
 public AtomicFile(File file){base=file;temp=new File(file.getPath()+".new");}
 public FileInputStream openRead() throws IOException{
  if(writePolicy!=null)writePolicy.read(base);
  return new FileInputStream(base);
 }
 public FileOutputStream startWrite() throws IOException{
  if(writePolicy!=null){writePolicy.start(base);return new FileOutputStream(temp);}
  entered.countDown();
  try { if (!proceed.await(5,TimeUnit.SECONDS)) throw new IOException("test deadline");} catch(InterruptedException e){throw new IOException(e);}
  throw new IOException("injected write failure");
 }
 public void finishWrite(FileOutputStream stream)throws IOException{stream.close();
  if(writePolicy!=null && !writePolicy.commit(base)){temp.delete();return;}
  Files.move(temp.toPath(),base.toPath(),StandardCopyOption.REPLACE_EXISTING);}
 public void failWrite(FileOutputStream stream){try{stream.close();}catch(IOException ignored){}temp.delete();}
}
