"""Draw Alambic.png: the panel as Rack shows it, without running Rack.

res/Alambic.svg with Rack's own component graphics placed where
AlambicWidget (src/Alambic.cpp) puts its widgets, the screen blank. The
positions below repeat that file's millimetres: change both together.

    python3 vcv/OrnamentCrimeAlambic/res-src/preview.py \
        "/Applications/VCV Rack 2 Free.app/Contents/Resources/res/ComponentLibrary"

needs rsvg-convert (librsvg) on the PATH. Rack's component graphics are
VCV's, under CC BY-NC 4.0: the picture it makes carries them.
"""

import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PANEL = os.path.join(HERE, "..", "res", "Alambic.svg")
OUT = os.path.join(HERE, "Alambic.png")

MM_PER_PX = 25.4 / 75  # Rack's mm2px, inverted
WIDTH, HEIGHT = 50.8, 128.5
CENTRE = WIDTH / 2
COLUMNS = (CENTRE - 12.0, CENTRE + 12.0)
JACKS_X = tuple(CENTRE + d for d in (-16.8, -5.6, 5.6, 16.8))
SCREW = 15 * MM_PER_PX  # RACK_GRID_WIDTH


def main() -> None:
    library = sys.argv[1]
    parts = []

    def put(name: str, x: float, y: float, size_px: float) -> None:
        size = size_px * MM_PER_PX
        href = name + ".svg"
        parts.append(
            f'<image href="{href}" x="{x - size / 2:.3f}" y="{y - size / 2:.3f}" '
            f'width="{size:.3f}" height="{size:.3f}"/>'
        )

    for x in COLUMNS:
        put("TL1105_0", x, 46.8, 15.36)
        put("RoundLargeBlackKnob_bg", x, 62.8, 36)
        put("RoundLargeBlackKnob", x, 62.8, 36)
        put("TL1105_0", x, 75.4, 15.36)
    for x in JACKS_X:
        for y in (88.0, 101.2, 113.8):
            put("PJ301M", x, y, 23.7)
    for x in (SCREW * 1.5, WIDTH - SCREW * 1.5):
        for y in (SCREW / 2, HEIGHT - SCREW / 2):
            put("ScrewBlack", x, y, 15)

    with open(PANEL, encoding="utf-8") as file:
        panel = file.read()
    inner = panel[panel.index(">", panel.index("<svg")) + 1 : panel.rindex("</svg>")]
    screen = f'<rect x="{CENTRE - 23}" y="9" width="46" height="23" fill="#101010"/>'
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}mm" height="{HEIGHT}mm" '
        f'viewBox="0 0 {WIDTH} {HEIGHT}">{inner}{screen}{"".join(parts)}</svg>'
    )
    # librsvg reads no image outside the drawing's own folder: the graphics
    # are copied beside it.
    with tempfile.TemporaryDirectory() as folder:
        for name in {"TL1105_0", "RoundLargeBlackKnob_bg", "RoundLargeBlackKnob", "PJ301M", "ScrewBlack"}:
            shutil.copy(os.path.join(library, name + ".svg"), folder)
        drawing = os.path.join(folder, "preview.svg")
        with open(drawing, "w", encoding="utf-8") as file:
            file.write(svg)
        subprocess.run(["rsvg-convert", "-w", "460", drawing, "-o", OUT], check=True)


if __name__ == "__main__":
    main()
