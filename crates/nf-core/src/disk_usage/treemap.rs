//! The squarified treemap layout (Bruls, Huizing and van Wijk, 2000): split
//! a rectangle into one tile per size, each tile's area in proportion to
//! its size, with tiles as close to squares as the sizes allow so their
//! labels stay readable.

/// A rectangle in points, origin top-left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn area(&self) -> f32 {
        self.w.max(0.0) * self.h.max(0.0)
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    /// The rectangle shrunk by `left`, `top`, `right`, `bottom` (never
    /// below zero size).
    pub fn inset(&self, left: f32, top: f32, right: f32, bottom: f32) -> Rect {
        Rect {
            x: self.x + left,
            y: self.y + top,
            w: (self.w - left - right).max(0.0),
            h: (self.h - top - bottom).max(0.0),
        }
    }
}

/// One tile per size, in the same order. `sizes` should be sorted largest
/// first (the layout is only squarified for that order); zero sizes get
/// empty tiles.
pub fn squarify(sizes: &[u64], area: Rect) -> Vec<Rect> {
    let mut out = vec![Rect::new(area.x, area.y, 0.0, 0.0); sizes.len()];
    let total: f64 = sizes.iter().map(|&s| s as f64).sum();
    if total <= 0.0 || area.area() <= 0.0 {
        return out;
    }
    let scale = area.w as f64 * area.h as f64 / total;
    let areas: Vec<f64> = sizes.iter().map(|&s| s as f64 * scale).collect();
    let (mut x, mut y, mut w, mut h) = (area.x as f64, area.y as f64, area.w as f64, area.h as f64);
    let mut start = 0;
    while start < areas.len() {
        if areas[start] <= 0.0 || w <= 0.0 || h <= 0.0 {
            break;
        }
        let side = w.min(h);
        // Grow the row while that makes its worst tile more square.
        let mut end = start + 1;
        let mut sum = areas[start];
        let mut worst = worst_ratio(&areas[start..end], sum, side);
        while end < areas.len() && areas[end] > 0.0 {
            let next_sum = sum + areas[end];
            let next = worst_ratio(&areas[start..=end], next_sum, side);
            if next > worst {
                break;
            }
            worst = next;
            sum = next_sum;
            end += 1;
        }
        if w >= h {
            // A column along the left edge.
            let col = sum / h;
            let mut top = y;
            for i in start..end {
                let tile = areas[i] / col;
                out[i] = rect(x, top, col, tile);
                top += tile;
            }
            x += col;
            w -= col;
        } else {
            // A row along the top edge.
            let row = sum / w;
            let mut left = x;
            for i in start..end {
                let tile = areas[i] / row;
                out[i] = rect(left, y, tile, row);
                left += tile;
            }
            y += row;
            h -= row;
        }
        start = end;
    }
    out
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect::new(x as f32, y as f32, w as f32, h as f32)
}

/// The worst aspect ratio in a row of `areas` summing to `sum`, laid
/// along a side of length `side`.
fn worst_ratio(areas: &[f64], sum: f64, side: f64) -> f64 {
    let side2 = side * side;
    let sum2 = sum * sum;
    areas
        .iter()
        .map(|&a| (side2 * a / sum2).max(sum2 / (side2 * a)))
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn areas_follow_sizes_and_fill_the_rectangle() {
        let sizes = [600, 300, 200, 100, 50, 30, 20];
        let area = Rect::new(10.0, 20.0, 400.0, 300.0);
        let tiles = squarify(&sizes, area);
        let total: u64 = sizes.iter().sum();
        for (tile, size) in tiles.iter().zip(sizes) {
            let expected = area.area() * size as f32 / total as f32;
            assert!(close(tile.area(), expected), "{tile:?} for {size}");
            assert!(tile.x >= area.x - 0.01 && tile.y >= area.y - 0.01);
            assert!(tile.x + tile.w <= area.x + area.w + 0.01);
            assert!(tile.y + tile.h <= area.y + area.h + 0.01);
        }
        // No two tiles overlap.
        for (i, a) in tiles.iter().enumerate() {
            for b in &tiles[i + 1..] {
                let overlap_w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                let overlap_h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
                assert!(overlap_w <= 0.01 || overlap_h <= 0.01, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn equal_sizes_make_squares() {
        let tiles = squarify(&[1, 1, 1, 1], Rect::new(0.0, 0.0, 100.0, 100.0));
        for tile in tiles {
            assert!(close(tile.w, 50.0) && close(tile.h, 50.0), "{tile:?}");
        }
    }

    #[test]
    fn zero_sizes_and_empty_areas_give_empty_tiles() {
        let tiles = squarify(&[10, 0], Rect::new(0.0, 0.0, 10.0, 10.0));
        assert!(close(tiles[0].area(), 100.0));
        assert_eq!(tiles[1].area(), 0.0);
        assert!(squarify(&[0, 0], Rect::new(0.0, 0.0, 10.0, 10.0))
            .iter()
            .all(|t| t.area() == 0.0));
        assert!(squarify(&[5], Rect::new(0.0, 0.0, 0.0, 10.0))
            .iter()
            .all(|t| t.area() == 0.0));
        assert!(squarify(&[], Rect::new(0.0, 0.0, 10.0, 10.0)).is_empty());
    }

    #[test]
    fn rect_helpers() {
        let r = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(r.contains(0.0, 9.9));
        assert!(!r.contains(10.0, 5.0));
        assert_eq!(r.inset(1.0, 2.0, 3.0, 4.0), Rect::new(1.0, 2.0, 6.0, 4.0));
        assert_eq!(r.inset(8.0, 0.0, 8.0, 0.0).w, 0.0);
    }
}
