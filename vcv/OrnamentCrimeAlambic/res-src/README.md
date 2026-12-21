# The panel's source

`Alambic.svg` here is the panel as drawn, its labels as text in Nunito
Bold (SIL Open Font Licence), the font VCV Rack ships in its
`res/fonts/Nunito-Bold.ttf`. Rack's SVG renderer draws no `<text>`, so the
plugin ships `../res/Alambic.svg`, the same drawing with every text turned
into a path. After a change here, regenerate it with Inkscape (1.4 used),
from the repository's root, giving Inkscape Rack's fonts through a
fontconfig file that names their folder:

```sh
cat > /tmp/fonts.conf <<'XML'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <dir>/Applications/VCV Rack 2 Free.app/Contents/Resources/res/fonts</dir>
</fontconfig>
XML
FONTCONFIG_FILE=/tmp/fonts.conf /Applications/Inkscape.app/Contents/MacOS/inkscape \
  --export-text-to-path --export-plain-svg \
  --export-filename=vcv/OrnamentCrimeAlambic/res/Alambic.svg \
  vcv/OrnamentCrimeAlambic/res-src/Alambic.svg
```

Without the font, Inkscape puts another in its place without a word: look
at the result. Check that `res/Alambic.svg` holds no `<text` but in its
comment, and look at it in Rack: the components are Rack's widgets, placed
in `../src/Alambic.cpp` at the millimetres this drawing leaves room for.

`Alambic.png` here shows the panel as Rack draws it, without running Rack:
`res/Alambic.svg` with Rack's own component graphics placed at the
widgets' positions, the screen blank. `preview.py` draws it again, from
the folder of those graphics (it says how, and repeats the widgets'
positions: change them with `../src/Alambic.cpp`). The knob, button, jack
and screw graphics in it are © VCV, under CC BY-NC 4.0
(<https://creativecommons.org/licenses/by-nc/4.0/>); the plugin does not
ship the picture.
