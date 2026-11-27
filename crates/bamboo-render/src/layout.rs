use bamboo_font::CellMetrics;

/// Converts a padding in points to physical pixels for a display scale factor.
pub fn scaled_padding(padding_pt: (f32, f32), scale_factor: f64) -> (u32, u32) {
    let scale = |points: f32| (f64::from(points) * scale_factor).round().max(0.0) as u32;
    (scale(padding_pt.0), scale(padding_pt.1))
}

/// The height of the tab bar in physical pixels: `tab_bar_pt` points at the display's
/// scale, but never shorter than a cell. `0` (no bar) when `tab_bar_pt` is not positive.
pub fn tab_bar_height(tab_bar_pt: f32, scale_factor: f64, metrics: CellMetrics) -> u32 {
    if tab_bar_pt <= 0.0 {
        return 0;
    }
    let scaled = (f64::from(tab_bar_pt) * scale_factor).round().max(0.0) as u32;
    scaled.max(metrics.height)
}

/// The window size in physical pixels that fits a grid exactly, padding included.
pub fn grid_pixel_size(
    metrics: CellMetrics,
    rows: usize,
    cols: usize,
    padding: (u32, u32),
) -> (u32, u32) {
    (
        cols as u32 * metrics.width + 2 * padding.0,
        rows as u32 * metrics.height + 2 * padding.1,
    )
}

/// The `(rows, cols)` that fit in a window of `size` physical pixels, leaving `padding`
/// on every side. There is always at least one row and one column; leftover pixels stay
/// as background to the right and below.
pub fn grid_dimensions(
    size: (u32, u32),
    metrics: CellMetrics,
    padding: (u32, u32),
) -> (usize, usize) {
    let cols = size.0.saturating_sub(2 * padding.0) / metrics.width.max(1);
    let rows = size.1.saturating_sub(2 * padding.1) / metrics.height.max(1);
    (rows.max(1) as usize, cols.max(1) as usize)
}

/// The smallest window size in physical pixels that holds `rows` × `cols` cells.
pub fn min_window_size(
    metrics: CellMetrics,
    rows: usize,
    cols: usize,
    padding: (u32, u32),
) -> (u32, u32) {
    grid_pixel_size(metrics, rows, cols, padding)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_scales_with_the_display() {
        assert_eq!(scaled_padding((8.0, 6.0), 1.0), (8, 6));
        assert_eq!(scaled_padding((8.0, 6.0), 2.0), (16, 12));
        assert_eq!(scaled_padding((8.0, 6.0), 1.5), (12, 9));
        assert_eq!(scaled_padding((-1.0, 0.0), 2.0), (0, 0));
    }

    #[test]
    fn window_fits_the_grid_and_the_padding() {
        let metrics = CellMetrics {
            width: 17,
            height: 33,
            baseline: 26,
        };
        assert_eq!(grid_pixel_size(metrics, 24, 80, (16, 12)), (1392, 816));
    }

    const METRICS: CellMetrics = CellMetrics {
        width: 17,
        height: 33,
        baseline: 26,
    };

    #[test]
    fn dimensions_round_trip_with_the_pixel_size() {
        let size = grid_pixel_size(METRICS, 24, 80, (16, 12));
        assert_eq!(grid_dimensions(size, METRICS, (16, 12)), (24, 80));
    }

    #[test]
    fn leftover_pixels_do_not_add_a_cell() {
        // One pixel short of a 25th row and one short of an 81st column.
        let (width, height) = grid_pixel_size(METRICS, 24, 80, (16, 12));
        assert_eq!(
            grid_dimensions((width + 16, height + 32), METRICS, (16, 12)),
            (24, 80)
        );
        assert_eq!(
            grid_dimensions((width + 17, height + 33), METRICS, (16, 12)),
            (25, 81)
        );
        assert_eq!(
            grid_dimensions((width - 1, height - 1), METRICS, (16, 12)),
            (23, 79)
        );
    }

    #[test]
    fn a_taller_or_wider_cell_leaves_fewer_rows_and_columns_in_the_same_window() {
        let size = grid_pixel_size(METRICS, 24, 80, (16, 12));
        // `line-height` 1.5 and `letter-spacing` 4 pixels.
        let adjusted = CellMetrics {
            width: METRICS.width + 4,
            height: METRICS.height * 3 / 2,
            baseline: METRICS.baseline + 8,
        };
        let (rows, cols) = grid_dimensions(size, adjusted, (16, 12));
        assert_eq!((rows, cols), (16, 64));
        // Going back brings the grid back: the window does not change in between.
        assert_eq!(grid_dimensions(size, METRICS, (16, 12)), (24, 80));
    }

    #[test]
    fn dimensions_never_drop_below_one() {
        assert_eq!(grid_dimensions((10, 10), METRICS, (16, 12)), (1, 1));
        assert_eq!(grid_dimensions((0, 0), METRICS, (0, 0)), (1, 1));
    }

    #[test]
    fn the_tab_bar_scales_and_is_never_shorter_than_a_cell() {
        assert_eq!(tab_bar_height(32.0, 1.0, METRICS), 33, "the cell is taller");
        assert_eq!(tab_bar_height(32.0, 2.0, METRICS), 64);
        assert_eq!(tab_bar_height(32.0, 1.5, METRICS), 48);
        assert_eq!(tab_bar_height(0.0, 2.0, METRICS), 0, "no bar");
    }

    #[test]
    fn the_minimum_window_holds_the_minimum_grid() {
        let size = min_window_size(METRICS, 10, 40, (16, 12));
        assert_eq!(grid_dimensions(size, METRICS, (16, 12)), (10, 40));
    }
}
