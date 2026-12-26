# Timber Ledger · source checkpoint

The camp shows a small stack of cut wood while its actual stored timber is
nonzero. It is a presence cue, not a quantity estimate: the Camp Inspector
still shows the exact wood. No additional render quad or save field is needed.

Timber harvest is bounded by how much all remaining shelters can use, after
subtracting what is already stored. Any previously saved surplus stays in the
ledger; loading a legacy checkpoint does not spend, delete, or gather it.

A seeded camp rebuilt through the native packet moves from no stored wood, to
4 after one step, to 0 once it has spent 12 to build the first shelter. The
stockpile follows those transitions at compact and expanded viewport sizes.
The only changed atlas slot is 75. Device rendering and performance are not
qualified by the host replay. This checkpoint does not build or release an APK.
