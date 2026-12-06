# `-` — an empty slot

`-` is what a slot runs while no app is put in it (journal/D-046, D-054). It
sits at the top of the app menu, in a column of its own. Without a patch to
load, and after `PATCH RESET`, every slot runs it (journal/D-060).

It has no port, no setting and no input: every output it could reach is
left to the apps in the other slots. Its screen has no title and reads
`EMPTY SLOT` and `HOLD UP+DOWN: APPS`, the gesture that opens the app menu.

To empty a slot, pick `-` in the menu for it. The probe sees `-` like any
app, with nothing to set, read or do.
