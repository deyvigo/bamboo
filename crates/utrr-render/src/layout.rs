use utrr_font::CellMetrics;

/// Converts a padding in points to physical pixels for a display scale factor.
pub fn scaled_padding(padding_pt: (f32, f32), scale_factor: f64) -> (u32, u32) {
    let scale = |points: f32| (f64::from(points) * scale_factor).round().max(0.0) as u32;
    (scale(padding_pt.0), scale(padding_pt.1))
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
}
