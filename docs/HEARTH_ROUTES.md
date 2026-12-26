# Hearth Routes · source checkpoint

## Keep a route to food open

Camps now check whether stored and newly reachable food can feed the current
population before anybody gathers construction timber. They also postpone a
new shelter on a tick when somebody cannot eat. This changes how existing
supplies are spent; it does not create food or protect a stranded resident
from hunger.

A seeded test starts with one meal reachable and another food source cut off
by water. The stranded camp feeds one of two residents and leaves timber
untouched. Draining the flood in an otherwise identical save lets both eat
and timber work resumes. The test checks exact food and timber accounting and
replays a checkpoint for four subsequent ticks.

## Find backups on smaller screens

When there is not enough room for the header, tap the native **Backup**
button to open **World files**: export a backup, inspect a backup, or open
your world copies. Inspection and restore still use the existing safeguards.
When the header fits, Backup still goes straight to export.

## Watch grazers browse

A standing grazer now lowers its head when it actually gains energy from
eating. If it moves that tick, the walking pose takes precedence. This
adds one original procedural atlas cell and does not change hunger, feeding,
save data, or the Vulkan renderer. The native replay checked the pose on an
actual forage tick and its return to idle once the forage was exhausted.

This is a source checkpoint, not an installable update. Android-size control
tests do not replace a physical Fold test.
