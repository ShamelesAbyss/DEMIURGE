# Wildlife Trails · source checkpoint

A small ground ring follows the selected live animal by stable ID. A
missing or offscreen animal shows no ground marker, and loading a world
clears the transient selection. One optional atlas instance uses spare
foreground capacity; slot 90 is the only added atlas cell.

Land animals only detect another animal in their existing sensing
radius if the nearby target has a passable route within that range.
The check runs only when the bounded scan finds a matching animal.
The terrain rules, save format and inspection coordinates are unchanged.

Surface resize, pause, or recreation invalidates a held touch stream.
Pan or pinch resumes only with a fresh gesture; a stale finger lift
cannot act on the new view. This runs through the same Android/native
host and does not replace it.

The host fixture proves the same inspection ring moves one tile with
its real target, and a separate lava fixture verifies the corrected
predator route. The First Life native save-reopen fixture checks
continued byte parity. No new APK, actual phone, or Fold proof.
