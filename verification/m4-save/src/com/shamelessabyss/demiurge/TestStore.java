package com.shamelessabyss.demiurge;
import android.content.Context;
import android.os.Handler;
import android.util.AtomicFile;
import java.nio.file.*;
import java.io.*;
import java.util.*;
import java.util.concurrent.*;
public class TestStore {
 static final byte[] saved = {68,77,69,49,65};
 static TerrainStore.ReadResult result;
 static TerrainStore.LoadListener record = (session, loaded) -> result=loaded;
 static TerrainStore.WriteErrorListener staleError = session -> {throw new AssertionError("old callback delivered");};
 static void dispatchUntilResult() throws Exception {
  for(int i=0;i<3 && result==null;i++){
   Runnable r=Handler.queue.poll(3, TimeUnit.SECONDS);
   if(r==null)throw new AssertionError("load callback missing");
   r.run();
  }
  if(result==null)throw new AssertionError("load callback missing");
 }
 static void check(boolean condition) {if(!condition)throw new AssertionError();}
 public static void main(String[] args) throws Exception {
  try{
   File dir=Files.createTempDirectory("dm-test-world").toFile();
   Path file=dir.toPath().resolve("demiurge-terrain-v1.dme");
   Files.write(file,saved);
   TerrainStore s=TerrainStore.get(new Context(dir));
   long initial=s.load(record);
   dispatchUntilResult();
   check(result.state==TerrainStore.State.LOADED && !result.writeBlocked);
   check(TerrainStore.MAX_PAYLOAD_BYTES==558136);
   check(s.save(initial,new byte[558136],staleError));
   check(AtomicFile.entered.await(5,TimeUnit.SECONDS));
   result=null;
   long recreated=s.load(record);
   AtomicFile.proceed.countDown();
   dispatchUntilResult();
   check(result.state==TerrainStore.State.LOADED && result.writeBlocked);
   check(Arrays.equals(saved,result.bytes) && Arrays.equals(saved,Files.readAllBytes(file)));
   check(!s.save(recreated,new byte[]{1},staleError));
   check(Arrays.equals(saved,Files.readAllBytes(file)));
   System.out.println("PASS: pending-writer failure overlaps Activity recreation, retained bytes loaded and autosave blocked");
   System.exit(0);
  } catch(Throwable t){t.printStackTrace();System.exit(1);}
 }
}
