# Restore a portable world backup

1. Open **Inspect backup** and choose a DME file. The full Rust decoder checks
   it and shows the seed, lab tick, and camp facts. Cancellation and invalid
   files cannot start a restore.
2. Choose **Restore…**, review the summary, and choose **Replace world**.
   Closing or cancelling that confirmation leaves the world untouched.
3. The game pauses input while it writes and reads back a private recovery
   copy of the exact previous live world. Only then can the primary save be
   replaced. The imported world opens paused with no armed brush.
4. **Previous world** in the inspection dialog, or **Inspect previous** after
   restoring, shows the last retained world. The same confirmation is needed
   to restore it. This is one slot; a successful restore updates it.

Inspecting does not re-open a selected provider when you confirm. Only the
exact already-validated in-memory bytes are used. A same-world file does not
write a new save. The source document is never written or given a persistent
grant. DME1/DME2/DME3 encoding is unchanged.

Earlier autosaves, restore writes, and later Activity loads share one serial
storage worker. Both private files use Android AtomicFile with sync and exact
byte readback. A recovery-write failure leaves the primary untouched. Failure
to verify the new primary triggers verified rollback; if rollback cannot be
verified, the prior-world copy remains and autosave is blocked until restart.
A destroyed Activity discards its staged native candidate; a new Activity can
only load the result ordered through the save worker.

This does not guarantee hardware crash consistency beyond platform AtomicFile
behavior. The tests exercise Rust staging/consumption and JVM write-fault,
rollback, busy, no-change and recreated-session behavior. The native device
picker, actual Android filesystem, power interruption and fold/resume still
need device qualification.
