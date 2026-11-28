//! Whether the place the window was saved at can still be used: the strip of its tab bar
//! has to be on a screen that is connected now, with room to grab it.

/// The least of the strip of the tab bar that has to be on one screen, in points.
const MIN_GRAB: (f32, f32) = (40.0, 20.0);

/// A screen, in points, in the coordinates of the desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Whether a window whose frame starts at `position`, `width` points wide and with a
/// tab bar `bar` points tall, can be grabbed there: the strip of its tab bar overlaps one
/// of `screens` by at least [`MIN_GRAB`].
pub fn visible(position: (f32, f32), width: f32, bar: f32, screens: &[Screen]) -> bool {
    let (x, y) = position;
    screens.iter().any(|screen| {
        let across = (x + width).min(screen.x + screen.width) - x.max(screen.x);
        let down = (y + bar).min(screen.y + screen.height) - y.max(screen.y);
        across >= MIN_GRAB.0 && down >= MIN_GRAB.1
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A laptop screen of 1512 × 982 at the origin, and an external one of 1920 × 1080
    /// to its left.
    const LAPTOP: Screen = Screen {
        x: 0.0,
        y: 0.0,
        width: 1512.0,
        height: 982.0,
    };
    const EXTERNAL: Screen = Screen {
        x: -1920.0,
        y: -98.0,
        width: 1920.0,
        height: 1080.0,
    };

    fn seen(position: (f32, f32), screens: &[Screen]) -> bool {
        visible(position, 900.0, 36.0, screens)
    }

    #[test]
    fn a_window_inside_a_screen_is_visible() {
        assert!(seen((100.0, 40.0), &[LAPTOP]));
        assert!(
            seen((-1500.0, 200.0), &[LAPTOP, EXTERNAL]),
            "on the left one"
        );
    }

    #[test]
    fn a_window_half_out_over_an_edge_is_kept_while_its_bar_can_be_grabbed() {
        // 60 of its 900 still on the laptop, at the right.
        assert!(seen((1452.0, 300.0), &[LAPTOP]));
        // Only 30 left: less than 40 across.
        assert!(!seen((1482.0, 300.0), &[LAPTOP]));
        // Its bar 10 into the bottom of the screen: less than 20 down.
        assert!(!seen((100.0, 972.0), &[LAPTOP]));
        assert!(seen((100.0, 950.0), &[LAPTOP]));
    }

    #[test]
    fn a_window_on_a_screen_that_is_gone_is_not_visible() {
        assert!(!seen((-1500.0, 200.0), &[LAPTOP]));
        assert!(!seen((5000.0, 5000.0), &[LAPTOP, EXTERNAL]));
        assert!(!seen((100.0, 40.0), &[]), "no screens");
    }
}
