//! The envelope picture under `CONTOUR`'s settings (journal/D-new-contour-envelope-applet).
//!
//! Draws the full theoretical silhouette of the active model in the bottom
//! `128 × 24` pixels, thickens and underlines the segment of the selected
//! setting, overlays a live playhead while the envelope runs, and places
//! compact `GATE`, `ENV` bar and `EOC` indicators along the right edge.

use super::engine::FULL_SCALE_MV;
use super::preview::Silhouette;

use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT};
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
