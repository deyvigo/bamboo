//! Box drawing, block elements and Powerline separators, drawn with code instead of with
//! the glyphs of a font, so they fit the cell exactly and join with their neighbors.
//!
//! Every function draws into a `width × height` coverage bitmap, the first row on top,
//! keeping the larger value where two shapes overlap.

/// The `Part::font` that says a glyph is drawn by this module and not by a font. `glyph`
/// is then the char itself.
pub(crate) const DRAWN_FONT: u8 = u8::MAX;

/// Whether `ch` is drawn by this module.
pub(crate) fn is_drawn(ch: char) -> bool {
    matches!(ch, '\u{2500}'..='\u{259f}' | '\u{e0b0}'..='\u{e0b7}')
}

/// Draws `ch` into `out`, which is `width × height` bytes. A char that is not
/// [`is_drawn`] draws nothing.
pub(crate) fn draw(ch: char, width: u32, height: u32, out: &mut [u8]) {
    let mut canvas = Canvas {
        w: width as i32,
        h: height as i32,
        out,
    };
    let light = ((width as f32 / 8.0).round() as i32).max(1);
    match ch {
        '\u{2500}'..='\u{257f}' => box_drawing(&mut canvas, ch, light),
        '\u{2580}'..='\u{259f}' => block(&mut canvas, ch),
        '\u{e0b0}'..='\u{e0b7}' => powerline(&mut canvas, ch, light as f32),
        _ => {}
    }
}

/// The weights of the arms (left, right, up, down) of each char from `U+2500` to
/// `U+257F`: 0 none, 1 light, 2 heavy, 3 double. The dashed lines, the arcs and the
/// diagonals have no arms here and are drawn apart.
const ARMS: &str = "\
1100 2200 0011 0022 0000 0000 0000 0000 \
0000 0000 0000 0000 0101 0201 0102 0202 \
1001 2001 1002 2002 0110 0210 0120 0220 \
1010 2010 1020 2020 0111 0211 0121 0112 \
0122 0221 0212 0222 1011 2011 1021 1012 \
1022 2021 2012 2022 1101 2101 1201 2201 \
1102 2102 1202 2202 1110 2110 1210 2210 \
1120 2120 1220 2220 1111 2111 1211 2211 \
1121 1112 1122 2121 1221 2112 1212 2221 \
2212 2122 1222 2222 0000 0000 0000 0000 \
3300 0033 0301 0103 0303 3001 1003 3003 \
0310 0130 0330 3010 1030 3030 0311 0133 \
0333 3011 1033 3033 3301 1103 3303 3310 \
1130 3330 3311 1133 3333 0000 0000 0000 \
0000 0000 0000 0000 1000 0010 0100 0001 \
2000 0020 0200 0002 1200 0012 2100 0021";

fn arms_of(ch: char) -> [u8; 4] {
    let index = ch as usize - 0x2500;
    let token = ARMS.split_whitespace().nth(index).unwrap_or("0000");
    let mut arms = [0; 4];
    for (arm, digit) in arms.iter_mut().zip(token.bytes()) {
        *arm = digit - b'0';
    }
    arms
}

struct Canvas<'a> {
    w: i32,
    h: i32,
    out: &'a mut [u8],
}

impl Canvas<'_> {
    /// Fills the pixels `x0..x1`, `y0..y1`, clipped to the cell.
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, value: u8) {
        for y in y0.max(0)..y1.min(self.h) {
            for x in x0.max(0)..x1.min(self.w) {
                self.plot(x, y, value);
            }
        }
    }

    fn plot(&mut self, x: i32, y: i32, value: u8) {
        let at = (y * self.w + x) as usize;
        self.out[at] = self.out[at].max(value);
    }

    /// Strokes the polyline `points` with the given thickness, anti-aliased.
    fn stroke(&mut self, points: &[(f32, f32)], thickness: f32) {
        for y in 0..self.h {
            for x in 0..self.w {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let distance = points
                    .windows(2)
                    .map(|segment| distance_to_segment(p, segment[0], segment[1]))
                    .fold(f32::INFINITY, f32::min);
                let coverage = (thickness / 2.0 + 0.5 - distance).clamp(0.0, 1.0);
                if coverage > 0.0 {
                    self.plot(x, y, (coverage * 255.0).round() as u8);
                }
            }
        }
    }

    /// Fills the shape `inside` says, anti-aliased with 8×8 samples per pixel.
    fn fill(&mut self, inside: impl Fn(f32, f32) -> bool) {
        const SAMPLES: i32 = 8;
        for y in 0..self.h {
            for x in 0..self.w {
                let mut hits = 0;
                for sy in 0..SAMPLES {
                    for sx in 0..SAMPLES {
                        let px = x as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
                        let py = y as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
                        hits += i32::from(inside(px, py));
                    }
                }
                if hits > 0 {
                    let coverage = hits as f32 / (SAMPLES * SAMPLES) as f32;
                    self.plot(x, y, (coverage * 255.0).round() as u8);
                }
            }
        }
    }
}

fn distance_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length_squared).clamp(0.0, 1.0)
    };
    let (cx, cy) = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}

// --- box drawing ---

/// The thickness of a line of weight `weight`, with `light` pixels for a light one.
fn thickness(weight: u8, light: i32) -> i32 {
    match weight {
        0 => 0,
        1 => light,
        2 => light * 2,
        _ => light * 3,
    }
}

fn box_drawing(canvas: &mut Canvas, ch: char, light: i32) {
    let (w, h) = (canvas.w, canvas.h);
    match ch {
        '\u{2504}'..='\u{250b}' => {
            let index = ch as u32 - 0x2504;
            let dashes = if index < 4 { 3 } else { 4 };
            dashed(canvas, light, dashes, index % 4);
        }
        '\u{254c}'..='\u{254f}' => dashed(canvas, light, 2, ch as u32 - 0x254c),
        '\u{256d}'..='\u{2570}' => {
            // The corner the arc is centered on, and the direction to the inside.
            let (corner, sx, sy) = match ch {
                '\u{256d}' => ((w, h), -1.0, -1.0),
                '\u{256e}' => ((0, h), 1.0, -1.0),
                '\u{256f}' => ((0, 0), 1.0, 1.0),
                _ => ((w, 0), -1.0, 1.0),
            };
            arc(canvas, corner, (sx, sy), light);
        }
        '\u{2571}'..='\u{2573}' => {
            let thickness = light as f32;
            let (w, h) = (w as f32, h as f32);
            // The lines go on past the cell and the clipping cuts them at its edges.
            if ch != '\u{2572}' {
                canvas.stroke(&[(-w, 2.0 * h), (2.0 * w, -h)], thickness);
            }
            if ch != '\u{2571}' {
                canvas.stroke(&[(-w, -h), (2.0 * w, 2.0 * h)], thickness);
            }
        }
        _ => {
            let [left, right, up, down] = arms_of(ch);
            let mut rects = Vec::new();
            arm_rects(w, h, light, [left, right], [up, down], &mut rects);
            for [x0, x1, y0, y1] in rects {
                canvas.rect(x0, y0, x1, y1, 255);
            }
            rects = Vec::new();
            arm_rects(h, w, light, [up, down], [left, right], &mut rects);
            for [y0, y1, x0, x1] in rects {
                canvas.rect(x0, y0, x1, y1, 255);
            }
        }
    }
}

/// The rectangles `[a0, a1, b0, b1]` of the two arms along an axis of length `len`, in a
/// cell `across` pixels wide in the other direction. `along` holds the weights of the
/// arms (the first one toward the start of the axis) and `perpendicular` those of the
/// arms of the other axis, which cross them in the middle.
fn arm_rects(
    len: i32,
    across: i32,
    light: i32,
    along: [u8; 2],
    perpendicular: [u8; 2],
    out: &mut Vec<[i32; 4]>,
) {
    let [before, after] = perpendicular;
    let crossing = thickness(before, light).max(thickness(after, light));
    let start = (len - crossing) / 2;
    let double_crossing = before == 3 || after == 3;

    for (index, weight) in along.into_iter().enumerate() {
        if weight == 0 {
            continue;
        }
        let toward_start = index == 0;
        let band = thickness(weight, light);
        let b0 = (across - band) / 2;
        // A double line is two bands of one light thickness with a gap of one between.
        let bands: &[(i32, i32, bool)] = if weight == 3 {
            &[
                (b0, b0 + light, true),
                (b0 + 2 * light, b0 + 3 * light, false),
            ]
        } else {
            &[(b0, b0 + band, true)]
        };
        for &(low, high, first_band) in bands {
            let own = if first_band { before } else { after };
            let reach = if weight == 3 && double_crossing {
                // Each line of a double arm meets the line of the crossing next to it,
                // and the outer one goes around the corner.
                if toward_start {
                    if own != 0 {
                        start + light
                    } else {
                        start + crossing
                    }
                } else if own != 0 {
                    start + crossing - light
                } else {
                    start
                }
            } else if double_crossing && before != 0 && after != 0 {
                if toward_start {
                    start + light
                } else {
                    start + crossing - light
                }
            } else if toward_start {
                start + crossing
            } else {
                start
            };
            if toward_start {
                out.push([0, reach, low, high]);
            } else {
                out.push([reach, len, low, high]);
            }
        }
    }
}

/// A line of `dashes` dashes, horizontal or vertical, light or heavy; `kind` is 0 for a
/// light horizontal one, 1 heavy horizontal, 2 light vertical and 3 heavy vertical.
fn dashed(canvas: &mut Canvas, light: i32, dashes: i32, kind: u32) {
    let vertical = kind >= 2;
    let band = thickness(if kind.is_multiple_of(2) { 1 } else { 2 }, light);
    let (len, across) = if vertical {
        (canvas.h, canvas.w)
    } else {
        (canvas.w, canvas.h)
    };
    let b0 = (across - band) / 2;
    let period = len as f32 / dashes as f32;
    let gap = (period / 4.0).round().max(1.0) as i32;
    for index in 0..dashes {
        let from = (index as f32 * period).round() as i32;
        let to = ((index + 1) as f32 * period).round() as i32;
        let (a0, a1) = (from + gap / 2, to - (gap - gap / 2));
        if vertical {
            canvas.rect(b0, a0, b0 + band, a1, 255);
        } else {
            canvas.rect(a0, b0, a1, b0 + band, 255);
        }
    }
}

/// A quarter of an ellipse centered on the cell corner `corner`, from the middle of one
/// edge to the middle of the other; `(sx, sy)` point to the inside of the cell.
fn arc(canvas: &mut Canvas, corner: (i32, i32), (sx, sy): (f32, f32), light: i32) {
    let (w, h) = (canvas.w, canvas.h);
    // The middle of the lines of the neighbors, so the arc meets them.
    let middle_x = ((w - light) / 2) as f32 + light as f32 / 2.0;
    let middle_y = ((h - light) / 2) as f32 + light as f32 / 2.0;
    let (cx, cy) = (corner.0 as f32, corner.1 as f32);
    let rx = if corner.0 == 0 {
        middle_x
    } else {
        w as f32 - middle_x
    };
    let ry = if corner.1 == 0 {
        middle_y
    } else {
        h as f32 - middle_y
    };
    // The last pixel before each edge is a straight stretch, so the arc meets the line of
    // the neighbor exactly and does not drift from it before the edge.
    let lead = 1.0;
    let (ex, ey) = (cx + sx * lead, cy + sy * lead);
    let (ax, ay) = (rx - lead, ry - lead);
    const STEPS: usize = 48;
    let mut points = vec![(cx + sx * rx, cy)];
    points.extend((0..=STEPS).map(|step| {
        let angle = step as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
        (ex + sx * ax * angle.cos(), ey + sy * ay * angle.sin())
    }));
    points.push((cx, cy + sy * ry));
    canvas.stroke(&points, light as f32);
}

// --- block elements ---

fn block(canvas: &mut Canvas, ch: char) {
    let (w, h) = (canvas.w, canvas.h);
    let code = ch as u32;
    // `n` eighths of the height or the width, rounded to pixels.
    let eighths = |total: i32, n: i32| (total as f32 * n as f32 / 8.0).round() as i32;
    let (half_w, half_h) = (eighths(w, 4), eighths(h, 4));
    match code {
        0x2580 => canvas.rect(0, 0, w, half_h, 255),
        0x2581..=0x2588 => {
            let n = (code - 0x2580) as i32;
            canvas.rect(0, eighths(h, 8 - n), w, h, 255);
        }
        0x2589..=0x258f => {
            let n = (0x2590 - code) as i32;
            canvas.rect(0, 0, eighths(w, n), h, 255);
        }
        0x2590 => canvas.rect(half_w, 0, w, h, 255),
        0x2591 => canvas.rect(0, 0, w, h, 64),
        0x2592 => canvas.rect(0, 0, w, h, 128),
        0x2593 => canvas.rect(0, 0, w, h, 191),
        0x2594 => canvas.rect(0, 0, w, eighths(h, 1), 255),
        0x2595 => canvas.rect(eighths(w, 7), 0, w, h, 255),
        _ => {
            // The quadrants: upper left, upper right, lower left, lower right.
            let (ul, ur, ll, lr) = match code {
                0x2596 => (false, false, true, false),
                0x2597 => (false, false, false, true),
                0x2598 => (true, false, false, false),
                0x2599 => (true, false, true, true),
                0x259a => (true, false, false, true),
                0x259b => (true, true, true, false),
                0x259c => (true, true, false, true),
                0x259d => (false, true, false, false),
                0x259e => (false, true, true, false),
                _ => (false, true, true, true),
            };
            if ul {
                canvas.rect(0, 0, half_w, half_h, 255);
            }
            if ur {
                canvas.rect(half_w, 0, w, half_h, 255);
            }
            if ll {
                canvas.rect(0, half_h, half_w, h, 255);
            }
            if lr {
                canvas.rect(half_w, half_h, w, h, 255);
            }
        }
    }
}

// --- Powerline ---

fn powerline(canvas: &mut Canvas, ch: char, light: f32) {
    let (w, h) = (canvas.w as f32, canvas.h as f32);
    let half = h / 2.0;
    match ch {
        // Solid triangles, pointing right and left.
        '\u{e0b0}' => canvas.fill(|x, y| x / w <= 1.0 - (y / half - 1.0).abs()),
        '\u{e0b2}' => canvas.fill(|x, y| (w - x) / w <= 1.0 - (y / half - 1.0).abs()),
        // The outline of those triangles: the two sides that meet at the tip. The lines
        // go on past the cell and the clipping cuts them at its edges.
        '\u{e0b1}' => canvas.stroke(
            &[(-0.15 * w, -0.075 * h), (w, half), (-0.15 * w, 1.075 * h)],
            light,
        ),
        '\u{e0b3}' => canvas.stroke(
            &[(1.15 * w, -0.075 * h), (0.0, half), (1.15 * w, 1.075 * h)],
            light,
        ),
        // Half ellipses, solid and hollow, bulging right and left.
        '\u{e0b4}' => canvas.fill(|x, y| (x / w).powi(2) + (y / half - 1.0).powi(2) <= 1.0),
        '\u{e0b6}' => {
            canvas.fill(|x, y| ((w - x) / w).powi(2) + (y / half - 1.0).powi(2) <= 1.0);
        }
        _ => {
            let (rx, ry) = (w - light / 2.0, half - light / 2.0);
            let sign = if ch == '\u{e0b5}' { 1.0 } else { -1.0 };
            let x0 = if ch == '\u{e0b5}' { 0.0 } else { w };
            const STEPS: usize = 64;
            let points: Vec<(f32, f32)> = (0..=STEPS)
                .map(|step| {
                    let angle = (step as f32 / STEPS as f32 - 0.5) * std::f32::consts::PI;
                    (x0 + sign * rx * angle.cos(), half + ry * angle.sin())
                })
                .collect();
            canvas.stroke(&points, light);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cell sizes the tests draw in: a big one, a small one and an odd one.
    const SIZES: [(u32, u32); 3] = [(17, 33), (8, 16), (13, 27)];

    fn render(ch: char, w: u32, h: u32) -> Vec<u8> {
        let mut out = vec![0; (w * h) as usize];
        draw(ch, w, h, &mut out);
        out
    }

    fn row(bitmap: &[u8], w: u32, y: u32) -> Vec<u8> {
        bitmap[(y * w) as usize..((y + 1) * w) as usize].to_vec()
    }

    fn column(bitmap: &[u8], w: u32, h: u32, x: u32) -> Vec<u8> {
        (0..h).map(|y| bitmap[(y * w + x) as usize]).collect()
    }

    fn at(bitmap: &[u8], w: u32, x: u32, y: u32) -> u8 {
        bitmap[(y * w + x) as usize]
    }

    fn total(bitmap: &[u8]) -> u32 {
        bitmap.iter().map(|&v| u32::from(v)).sum()
    }

    /// The number of separate stretches of ink in a line of pixels.
    fn runs(line: &[u8]) -> usize {
        let mut count = 0;
        let mut inside = false;
        for &v in line {
            if v > 0 && !inside {
                count += 1;
            }
            inside = v > 0;
        }
        count
    }

    /// Whether two bitmaps are the same but for a rounding step of the anti-aliasing.
    fn close(a: &[u8], b: &[u8]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.abs_diff(*y) <= 3)
    }

    fn mirrored(bitmap: &[u8], w: u32) -> Vec<u8> {
        bitmap
            .chunks(w as usize)
            .flat_map(|line| line.iter().rev().copied())
            .collect()
    }

    #[test]
    fn the_table_of_arms_has_one_entry_for_each_char_of_the_block() {
        assert_eq!(ARMS.split_whitespace().count(), 0x80);
    }

    #[test]
    fn what_is_drawn_is_the_boxes_the_blocks_and_the_first_separators() {
        for ch in [
            '\u{2500}', '\u{257f}', '\u{2580}', '\u{259f}', '\u{e0b0}', '\u{e0b7}',
        ] {
            assert!(is_drawn(ch), "{ch:?}");
        }
        for ch in [
            'a', ' ', '\u{24ff}', '\u{25a0}', '\u{e0af}', '\u{e0b8}', '\u{2800}',
        ] {
            assert!(!is_drawn(ch), "{ch:?}");
        }
    }

    #[test]
    fn a_light_line_is_one_band_across_the_whole_cell() {
        // 17 / 8 rounds to a light thickness of 2, centered in 33 rows.
        let bitmap = render('─', 17, 33);
        for y in 0..33 {
            let expected = if (15..17).contains(&y) { 255 } else { 0 };
            assert!(
                row(&bitmap, 17, y).iter().all(|&v| v == expected),
                "row {y}"
            );
        }
    }

    #[test]
    fn a_heavy_line_is_twice_as_thick_and_a_double_one_is_two_lines_with_a_gap() {
        let heavy = render('━', 17, 33);
        let rows: Vec<u32> = (0..33).filter(|&y| at(&heavy, 17, 0, y) > 0).collect();
        assert_eq!(rows, vec![14, 15, 16, 17]);
        let double = render('═', 17, 33);
        let rows: Vec<u32> = (0..33).filter(|&y| at(&double, 17, 0, y) > 0).collect();
        assert_eq!(rows, vec![13, 14, 17, 18]);
    }

    #[test]
    fn a_vertical_line_is_one_band_from_the_top_to_the_bottom() {
        let bitmap = render('│', 17, 33);
        for x in 0..17 {
            let expected = if (7..9).contains(&x) { 255 } else { 0 };
            assert!(
                column(&bitmap, 17, 33, x).iter().all(|&v| v == expected),
                "column {x}"
            );
        }
    }

    #[test]
    fn a_light_line_is_at_least_one_pixel_thick() {
        let bitmap = render('─', 6, 12);
        let rows = (0..12).filter(|&y| at(&bitmap, 6, 0, y) > 0).count();
        assert_eq!(rows, 1);
    }

    #[test]
    fn a_corner_covers_the_junction_without_a_bite() {
        let (w, h) = (17, 33);
        let corner = render('┌', w, h);
        // The vertical band is columns 7 and 8 and the horizontal one rows 15 and 16.
        for (x, y) in [(7, 15), (8, 15), (7, 16), (8, 16), (16, 15), (7, 32)] {
            assert_eq!(at(&corner, w, x, y), 255, "({x}, {y})");
        }
        for (x, y) in [(6, 15), (0, 15), (7, 14), (0, 0), (16, 0)] {
            assert_eq!(at(&corner, w, x, y), 0, "({x}, {y})");
        }
    }

    #[test]
    fn a_double_cross_leaves_its_center_empty() {
        let (w, h) = (17, 33);
        let cross = render('╬', w, h);
        assert_eq!(at(&cross, w, 8, 16), 0);
        assert_eq!(at(&cross, w, 0, 13), 255);
        assert_eq!(at(&cross, w, 5, 0), 255);
    }

    #[test]
    fn a_double_corner_joins_the_inner_lines_with_each_other() {
        let (w, h) = (17, 33);
        let corner = render('╔', w, h);
        // Vertical lines: columns 5 and 6 and 9 and 10; horizontal: rows 13 and 14 and
        // 17 and 18 (a light thickness of 2).
        assert_eq!(at(&corner, w, 5, 13), 255, "the outer corner");
        assert_eq!(at(&corner, w, 9, 17), 255, "the inner corner");
        assert_eq!(at(&corner, w, 5, 12), 0);
        assert_eq!(at(&corner, w, 4, 13), 0);
        assert_eq!(
            at(&corner, w, 9, 16),
            0,
            "the inner line goes down from its row"
        );
        assert_eq!(
            at(&corner, w, 8, 17),
            0,
            "and the inner row starts at its column"
        );
    }

    /// The edge of a straight line of this weight, to compare the edges of every char to.
    fn straight(weight: u8, vertical: bool) -> char {
        match (weight, vertical) {
            (1, false) => '─',
            (2, false) => '━',
            (3, false) => '═',
            (1, true) => '│',
            (2, true) => '┃',
            _ => '║',
        }
    }

    #[test]
    fn every_char_with_arms_meets_its_neighbors_edge_to_edge() {
        for (w, h) in SIZES {
            for code in 0x2500..=0x257f_u32 {
                let ch = char::from_u32(code).unwrap();
                let [left, right, up, down] = arms_of(ch);
                if left + right + up + down == 0 {
                    continue;
                }
                let bitmap = render(ch, w, h);
                let empty = vec![0; h as usize];
                let empty_row = vec![0; w as usize];
                let edge = |weight: u8, vertical: bool, side: u32| {
                    let line = render(straight(weight, vertical), w, h);
                    if vertical {
                        row(&line, w, side)
                    } else {
                        column(&line, w, h, side)
                    }
                };
                let left_edge = column(&bitmap, w, h, 0);
                let right_edge = column(&bitmap, w, h, w - 1);
                let top_edge = row(&bitmap, w, 0);
                let bottom_edge = row(&bitmap, w, h - 1);
                let expect = |weight: u8, vertical: bool, side: u32, empty: &Vec<u8>| {
                    if weight == 0 {
                        empty.clone()
                    } else {
                        edge(weight, vertical, side)
                    }
                };
                let what = format!("{ch} {code:#x} at {w}x{h}");
                assert_eq!(left_edge, expect(left, false, 0, &empty), "left of {what}");
                assert_eq!(
                    right_edge,
                    expect(right, false, 0, &empty),
                    "right of {what}"
                );
                assert_eq!(top_edge, expect(up, true, 0, &empty_row), "top of {what}");
                assert_eq!(
                    bottom_edge,
                    expect(down, true, 0, &empty_row),
                    "bottom of {what}"
                );
            }
        }
    }

    #[test]
    fn the_dashes_are_as_many_as_the_char_says() {
        for (w, h) in [(17, 33), (24, 48)] {
            let middle = |ch| row(&render(ch, w, h), w, h / 2 - 1);
            let side = |ch| column(&render(ch, w, h), w, h, w / 2 - 1);
            assert_eq!(runs(&middle('┄')), 3);
            assert_eq!(runs(&middle('┅')), 3);
            assert_eq!(runs(&middle('┈')), 4);
            assert_eq!(runs(&middle('╌')), 2);
            assert_eq!(runs(&side('┆')), 3);
            assert_eq!(runs(&side('┋')), 4);
            assert_eq!(runs(&side('╎')), 2);
        }
    }

    #[test]
    fn dashes_start_and_end_with_half_a_gap_so_neighbors_keep_the_rhythm() {
        let (w, h) = (24, 48);
        let line = row(&render('╌', w, h), w, h / 2);
        let gaps_at_the_edges = line.iter().take_while(|&&v| v == 0).count()
            + line.iter().rev().take_while(|&&v| v == 0).count();
        let gap_between = line
            .iter()
            .skip_while(|&&v| v == 0)
            .skip_while(|&&v| v > 0)
            .take_while(|&&v| v == 0)
            .count();
        assert!(gap_between > 0);
        assert_eq!(gaps_at_the_edges, gap_between);
    }

    #[test]
    fn an_arc_goes_from_the_middle_of_one_edge_to_the_middle_of_the_other() {
        for (w, h) in SIZES {
            let vertical = render('│', w, h);
            let horizontal = render('─', w, h);
            let top = row(&vertical, w, 0);
            let side_left = column(&horizontal, w, h, 0);
            let none_row = vec![0; w as usize];
            let none_column = vec![0; h as usize];
            // (char, the vertical edge it touches, the horizontal one)
            for (ch, top_edge, bottom_edge, left_edge, right_edge) in [
                ('╭', &none_row, &top, &none_column, &side_left),
                ('╮', &none_row, &top, &side_left, &none_column),
                ('╯', &top, &none_row, &side_left, &none_column),
                ('╰', &top, &none_row, &none_column, &side_left),
            ] {
                let arc = render(ch, w, h);
                let what = format!("{ch} at {w}x{h}");
                assert!(close(&row(&arc, w, 0), top_edge), "top of {what}");
                assert!(close(&row(&arc, w, h - 1), bottom_edge), "bottom of {what}");
                assert!(close(&column(&arc, w, h, 0), left_edge), "left of {what}");
                assert!(
                    close(&column(&arc, w, h, w - 1), right_edge),
                    "right of {what}"
                );
            }
        }
    }

    #[test]
    fn the_diagonals_go_from_corner_to_corner() {
        let (w, h) = (17, 33);
        let slash = render('╱', w, h);
        assert!(at(&slash, w, 0, h - 1) > 100);
        assert!(at(&slash, w, w - 1, 0) > 100);
        assert_eq!(at(&slash, w, 0, 0), 0);
        assert_eq!(at(&slash, w, w - 1, h - 1), 0);
        let back = render('╲', w, h);
        assert!(close(&mirrored(&slash, w), &back));
        let cross = render('╳', w, h);
        assert!(close(&mirrored(&cross, w), &cross));
        assert!(
            cross
                .iter()
                .zip(slash.iter().zip(&back))
                .all(|(c, (a, b))| *c == *a.max(b))
        );
    }

    #[test]
    fn the_full_block_is_all_ink_and_the_halves_add_up_to_it() {
        for (w, h) in SIZES {
            assert!(render('█', w, h).iter().all(|&v| v == 255));
            let sum = |chars: &[char]| -> Vec<u32> {
                let mut all = vec![0_u32; (w * h) as usize];
                for &ch in chars {
                    for (slot, v) in all.iter_mut().zip(render(ch, w, h)) {
                        *slot += u32::from(v);
                    }
                }
                all
            };
            for chars in [
                &['▀', '▄'][..],
                &['▌', '▐'],
                &['▘', '▝', '▖', '▗'],
                &['▚', '▞'],
                &['▛', '▗'],
                &['▜', '▖'],
                &['▙', '▝'],
                &['▟', '▘'],
            ] {
                assert!(sum(chars).iter().all(|&v| v == 255), "{chars:?} at {w}x{h}");
            }
        }
    }

    #[test]
    fn the_eighths_cover_their_fraction_of_the_cell() {
        let (w, h) = (16, 32);
        for n in 1..=8_u32 {
            let lower = render(char::from_u32(0x2580 + n).unwrap(), w, h);
            assert_eq!(total(&lower) / 255, w * (h * n / 8), "lower {n}/8");
        }
        for n in 1..=7_u32 {
            let left = render(char::from_u32(0x2590 - n).unwrap(), w, h);
            assert_eq!(total(&left) / 255, h * (w * n / 8), "left {n}/8");
        }
        assert_eq!(total(&render('▔', w, h)) / 255, w * 4);
        assert_eq!(total(&render('▕', w, h)) / 255, h * 2);
        assert_eq!(total(&render('▀', w, h)) / 255, w * h / 2);
    }

    #[test]
    fn the_shades_are_a_uniform_quarter_half_and_three_quarters() {
        for (ch, value) in [('░', 64), ('▒', 128), ('▓', 191)] {
            assert!(render(ch, 9, 17).iter().all(|&v| v == value), "{ch}");
        }
    }

    #[test]
    fn a_solid_triangle_fills_the_height_at_its_base_and_is_half_the_cell() {
        let (w, h) = (17, 33);
        let right = render('\u{e0b0}', w, h);
        // Near the corners the triangle is narrower than a pixel.
        let base = column(&right, w, h, 0);
        assert!(
            base[(h / 8) as usize..(h - h / 8) as usize]
                .iter()
                .all(|&v| v > 240),
            "the base"
        );
        assert!(
            at(&right, w, w - 1, h / 2) > 100,
            "the tip is in the middle"
        );
        assert!(at(&right, w, w - 2, h / 2) > 200);
        assert_eq!(at(&right, w, w - 1, 0), 0);
        assert_eq!(at(&right, w, w - 1, h - 1), 0);
        let area = f64::from(total(&right)) / 255.0;
        assert!((area - f64::from(w * h) / 2.0).abs() < 4.0, "{area}");
        assert_eq!(mirrored(&right, w), render('\u{e0b2}', w, h));
    }

    #[test]
    fn a_powerline_arrow_is_an_outline_with_an_empty_inside() {
        let (w, h) = (17, 33);
        let arrow = render('\u{e0b1}', w, h);
        assert!(at(&arrow, w, w - 1, h / 2) > 200, "the tip");
        assert_eq!(at(&arrow, w, 2, h / 2), 0, "the inside");
        assert!(
            at(&arrow, w, 0, 0) > 0 || at(&arrow, w, 1, 1) > 0,
            "it reaches the corner"
        );
        assert!(close(&mirrored(&arrow, w), &render('\u{e0b3}', w, h)));
    }

    #[test]
    fn the_powerline_half_circles_touch_the_edges_and_have_the_right_area() {
        let (w, h) = (17, 33);
        let solid = render('\u{e0b4}', w, h);
        assert!(
            column(&solid, w, h, 0).iter().all(|&v| v > 240),
            "the flat side"
        );
        let area = f64::from(total(&solid)) / 255.0;
        let expected = std::f64::consts::PI / 4.0 * f64::from(w * h);
        assert!((area - expected).abs() < 6.0, "{area} vs {expected}");
        assert!(close(&mirrored(&solid, w), &render('\u{e0b6}', w, h)));
        let hollow = render('\u{e0b5}', w, h);
        assert_eq!(at(&hollow, w, 2, h / 2), 0, "the inside");
        assert!(at(&hollow, w, w - 2, h / 2) > 100, "the bulge");
        assert!(close(&mirrored(&hollow, w), &render('\u{e0b7}', w, h)));
    }

    #[test]
    fn the_solid_separators_are_symmetric_about_the_middle_row() {
        let (w, h) = (17, 33);
        for ch in ['\u{e0b0}', '\u{e0b2}', '\u{e0b4}', '\u{e0b6}'] {
            let cell = render(ch, w, h);
            let flipped: Vec<u8> = cell.chunks(w as usize).rev().flatten().copied().collect();
            assert_eq!(cell, flipped, "{ch:?}");
        }
    }

    #[test]
    fn nothing_that_is_not_drawn_draws_anything() {
        assert_eq!(total(&render('a', 8, 16)), 0);
        assert_eq!(total(&render('\u{e0b8}', 8, 16)), 0);
    }

    #[test]
    fn every_drawn_char_draws_something_at_every_size() {
        for (w, h) in [(6, 12), (8, 16), (17, 33), (30, 60)] {
            let chars = ('\u{2500}'..='\u{259f}').chain('\u{e0b0}'..='\u{e0b7}');
            for ch in chars {
                assert!(total(&render(ch, w, h)) > 0, "{ch:?} at {w}x{h}");
            }
        }
    }
}
