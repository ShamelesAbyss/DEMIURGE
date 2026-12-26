# JVM autosave fault injection

From the repository root, run with JDK 17 or 21:

```sh
bash verification/m4-save/run.sh
```

The harness compiles the actual `TerrainStore.java` against test-only,
minimal Android API stubs. It suspends and then fails a write while a new
Activity's load is queued. That load must return the prior file bytes and
flag them as write-blocked, and the new session must not overwrite that file.

The stub injects I/O failure at `AtomicFile.startWrite`. This checks the
store's queue, failure latch, stale callback guard and disk byte preservation
for that case. It does not test Android's implementation of AtomicFile, an
actual Activity lifecycle, or the app's JNI/renderer. The stubs live outside
the Android package source tree; temporary class files are removed on exit.
