package android.util;
import java.io.*;
import java.nio.file.*;
import java.util.concurrent.*;
public class AtomicFile {
 public static final CountDownLatch entered=new CountDownLatch(1);
 public static final CountDownLatch proceed=new CountDownLatch(1);
 private final File base,temp;
 public AtomicFile(File file){base=file;temp=new File(file.getPath()+".new");}
 public FileInputStream openRead() throws IOException{return new FileInputStream(base);}
 public FileOutputStream startWrite() throws IOException{
  entered.countDown();
  try { if (!proceed.await(5,TimeUnit.SECONDS)) throw new IOException("test deadline");} catch(InterruptedException e){throw new IOException(e);}
  throw new IOException("injected write failure");
 }
 public void finishWrite(FileOutputStream stream)throws IOException{stream.close();Files.move(temp.toPath(),base.toPath(),StandardCopyOption.REPLACE_EXISTING);}
 public void failWrite(FileOutputStream stream){try{stream.close();}catch(IOException ignored){}temp.delete();}
}
