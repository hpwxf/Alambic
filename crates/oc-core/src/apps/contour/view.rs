//! The envelope picture under `CONTOUR`'s settings (journal/D-new-contour-envelope-applet).
//!
//! Draws the full theoretical silhouette of the active model in the bottom
//! `128 × 24` pixels, thickens and underlines the segment of the selected
//! setting, overlays a live playhead while the envelope runs, and places
//! compact `GATE`, `ENV` bar and `EOC` indicators along the right edge.

use super::engine::{FULL_SCALE_MV, bend};
use super::preview::Silhouette;

use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT};
use crate::gfx::plots::Area;
use crate::gfx::{self, Ink, Point, Ratio};
use crate::platform::MilliVolts;

/// Top of the picture: directly under the title and four rows of settings.
pub const TOP: i32 = 5 * ROW_HEIGHT;

/// Left edge of the silhouette plot.
const PLOT_LEFT: i32 = 1;

/// Width of the silhouette plot, in columns.
pub const COLUMNS: usize = 116;

/// Top row of the curve (100 % = 5 V).
const PLOT_TOP: i32 = TOP + 2;

/// Bottom row of the curve (0 % = 0 V), leaving `y = 63` for the highlight bar.
const PLOT_BOTTOM: i32 = HEIGHT_I32 - 3;

/// Height of the curve range, in pixels (`PLOT_BOTTOM - PLOT_TOP`).
const PLOT_SPAN: i32 = PLOT_BOTTOM - PLOT_TOP;

/// Row of the segment highlight bar under the curve.
const HIGHLIGHT_Y: i32 = HEIGHT_I32 - 1;

/// Left edge of the status column (`GATE`, `ENV` bar, `EOC`).
const STATUS_LEFT: i32 = 121;

/// Width of each status indicator.
const STATUS_WIDTH: i32 = 5;

/// Top row of the `GATE` lamp.
const GATE_TOP: i32 = TOP + 1;

/// Height of the `GATE` lamp.
const GATE_SIZE: i32 = 4;

/// Top row of the vertical `ENV` bargraph.
const BAR_TOP: i32 = TOP + 7;

/// Height of the vertical `ENV` bargraph.
const BAR_HEIGHT: i32 = 12;

/// Top row of the `EOC` lamp.
const EOC_TOP: i32 = HEIGHT_I32 - 3;

/// Draws the silhouette, segment highlight, live playhead and status column.
pub fn draw(
    frame: &mut FrameBuffer,
    silhouette: &Silhouette<COLUMNS>,
    gate_high: bool,
    env_mv: MilliVolts,
    eoc_high: bool,
) {
    // Subtle separator line separating the settings rows from the plot.
    gfx::dotted_hline(frame, 0, TOP, 128, 4, Ink::Lit);

    // Optional sustain-end marker (vertical dotted guide).
    if let Some(col) = silhouette.sustain_end {
        let x = PLOT_LEFT + i32::try_from(col).unwrap_or(0);
        gfx::dotted_vline(frame, x, PLOT_TOP, PLOT_SPAN + 1, 3, Ink::Lit);
    }

    // Main silhouette trace.
    let mut prev: Option<Point> = None;
    for (col, &height) in silhouette.heights.iter().enumerate() {
        let x = PLOT_LEFT + i32::try_from(col).unwrap_or(0);
        let y = row_of(height);
        let point = Point::new(x, y);
        if let Some(from) = prev {
            gfx::line(frame, from, point, Ink::Lit);
        } else {
            frame.set_pixel(x, y, true);
        }
        // Thicken the segment matching the selected setting.
        if let Some(span) = silhouette.highlight
            && col >= span.start
            && col <= span.end
        {
            let bold_y = if y > PLOT_TOP { y - 1 } else { y + 1 };
            frame.set_pixel(x, bold_y, true);
        }
        prev = Some(point);
    }

    // Underline under the highlighted segment on the bottom row.
    if let Some(span) = silhouette.highlight {
        let start_x = PLOT_LEFT + i32::try_from(span.start).unwrap_or(0);
        let width = i32::try_from(span.end.saturating_sub(span.start) + 1).unwrap_or(1);
        gfx::hline(frame, start_x, HIGHLIGHT_Y, width, Ink::Lit);
    }

    // Live playhead: vertical guide + 3×3 bead on the curve.
    if let Some(col) = silhouette.playhead
        && let Some(&height) = silhouette.heights.get(col)
    {
        let x = PLOT_LEFT + i32::try_from(col).unwrap_or(0);
        let y = row_of(height);
        gfx::dotted_vline(frame, x, PLOT_TOP, PLOT_SPAN + 1, 2, Ink::Lit);
        gfx::fill_rect(frame, x - 1, y - 1, 3, 3, Ink::Lit);
    }

    draw_status(frame, gate_high, env_mv, eoc_high);
}

/// Maps a silhouette height in thousandths (`0..=1_000`) to its screen row.
fn row_of(permille: u16) -> i32 {
    let offset = Ratio::new(i32::from(permille.min(1_000)), 1_000).of(PLOT_SPAN);
    PLOT_BOTTOM - offset
}

/// Draws the right-hand `GATE`, `ENV` bar and `EOC` indicators.
fn draw_status(frame: &mut FrameBuffer, gate_high: bool, env_mv: MilliVolts, eoc_high: bool) {
    if gate_high {
        gfx::fill_rect(
            frame,
            STATUS_LEFT,
            GATE_TOP,
            STATUS_WIDTH,
            GATE_SIZE,
            Ink::Lit,
        );
    } else {
        gfx::rect(
            frame,
            STATUS_LEFT,
            GATE_TOP,
            STATUS_WIDTH,
            GATE_SIZE,
            Ink::Lit,
        );
    }

    // ENV level bargraph with baseline.
    let bar_bottom = BAR_TOP + BAR_HEIGHT - 1;
    gfx::hline(frame, STATUS_LEFT, bar_bottom, STATUS_WIDTH, Ink::Lit);
    let filled = Ratio::new(env_mv.clamp(0, FULL_SCALE_MV), FULL_SCALE_MV).of(BAR_HEIGHT);
    if filled > 0 {
        gfx::fill_rect(
            frame,
            STATUS_LEFT + 1,
            bar_bottom - filled + 1,
            STATUS_WIDTH - 2,
            filled,
            Ink::Lit,
        );
    }

    // EOC pulse bar at the bottom right.
    if eoc_high {
        gfx::fill_rect(frame, STATUS_LEFT, EOC_TOP, STATUS_WIDTH, 2, Ink::Lit);
    } else {
        gfx::dotted_hline(frame, STATUS_LEFT, EOC_TOP + 1, STATUS_WIDTH, 2, Ink::Lit);
    }
}

/// Columns of the rising segment drawn beside `SHAPE`.
pub const SHAPE_ICON_WIDTH: i32 = 13;

/// Thousandths of full scale, the icon's vertical resolution before rows.
const ICON_SCALE: f32 = 1_000.0;

/// An attack bent by `shape` (`-100` log to `+100` exp), from the bottom left
/// to the top right of the row from `top`, from column `left`: the curve the
/// engine plays ([`bend`]), so the symbol cannot drift from the sound, as
/// `SUPERSAW` draws its waveform beside its own `SHAPE`.
pub fn shape_icon(frame: &mut FrameBuffer, left: i32, top: i32, shape: i16) {
    let area = Area {
        x: left,
        y: top,
        width: SHAPE_ICON_WIDTH,
        height: ROW_HEIGHT - 1,
        range: (0, 1_000),
    };
    let last = SHAPE_ICON_WIDTH - 1;
    let points = (0..SHAPE_ICON_WIDTH).map(|column| {
        #[expect(clippy::cast_precision_loss, reason = "a column is under 16")]
        let at = column as f32 / last as f32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "`bend` stays in 0..=1, so the product in 0..=1000"
        )]
        let height = (bend(at, shape) * ICON_SCALE + 0.5) as i32;
        Point::new(left + column, area.row(height))
    });
    gfx::polyline(frame, points, Ink::Lit);
}

#[cfg(test)]
mod tests {
    use super::{SHAPE_ICON_WIDTH, shape_icon};
    use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};

    const LEFT: i32 = 40;
    const TOP: i32 = 2 * ROW_HEIGHT;
    const BOTTOM: i32 = TOP + ROW_HEIGHT - 2;

    fn drawn(shape: i16) -> FrameBuffer {
        let mut frame = FrameBuffer::new();
        shape_icon(&mut frame, LEFT, TOP, shape);
        frame
    }

    /// The highest lit row of column `x`.
    fn highest(frame: &FrameBuffer, x: i32) -> Option<i32> {
        (0..8 * ROW_HEIGHT).find(|&y| frame.pixel(x, y))
    }

    #[test]
    fn it_rises_from_the_bottom_left_to_the_top_right_within_its_row() {
        for shape in [-100, -40, 0, 40, 100] {
            let frame = drawn(shape);
            for y in 0..8 * ROW_HEIGHT {
                for x in 0..WIDTH_I32 {
                    if frame.pixel(x, y) {
                        assert!(
                            (LEFT..LEFT + SHAPE_ICON_WIDTH).contains(&x),
                            "{shape}: column {x}"
                        );
                        assert!((TOP..=BOTTOM).contains(&y), "{shape}: row {y}");
                    }
                }
            }
            assert!(frame.pixel(LEFT, BOTTOM), "{shape}: starts at the bottom");
            assert!(
                frame.pixel(LEFT + SHAPE_ICON_WIDTH - 1, TOP),
                "{shape}: ends at the top"
            );
        }
    }

    #[test]
    fn it_bulges_up_when_exponential_and_sags_when_logarithmic() {
        // Halfway across, a straight attack is halfway up; `+` rises early
        // (above it), `-` late (below it), as the engine plays them.
        let middle = LEFT + (SHAPE_ICON_WIDTH - 1) / 2;
        let height =
            |shape| BOTTOM - highest(&drawn(shape), middle).expect("the middle column is lit");
        let straight = height(0);
        assert_eq!(straight, (BOTTOM - TOP) / 2, "linear: halfway up");
        assert!(height(100) > straight, "+100 % rises above the diagonal");
        assert!(height(-100) < straight, "-100 % stays below it");
        assert!(
            height(100) > height(40),
            "the further from 0, the more bent"
        );
    }
}
