use render::{Quad, TexRect};

const BAR_PERIODS: [f64; 4] = [0.5, 0.36, 0.62, 0.42];
const BAR_COLOR: u32 = 0x7F_DCFF;
const BAR_WIDTH: i32 = 2;
const BAR_STEP: i32 = 3;
const BAR_LEAST: i32 = 4;
const BAR_MOST: i32 = 12;
const BAR_STEPS: f64 = 5.0;
const BARS_AT: (i32, i32) = (3, 3);
const DOTS: usize = 3;
const DOT_COLOR: u32 = 0xD1_D1D0;
const DOT_SIZE: i32 = 3;
const DOT_STEP: i32 = 5;
const DOTS_AT: (i32, i32) = (2, 8);
const DOT_PERIOD: f64 = 0.9;
const DOT_DELAY: f64 = 0.3;
const DOT_FAINT: u8 = 51;

pub fn solid(white: TexRect, (x, y): (i32, i32), (width, height): (i32, i32), color: u32, alpha: u8) -> Quad {
    Quad::sprite(white, x as f32, y as f32, false).scaled(width as f32, height as f32).tint(color, alpha)
}

/// Even heights, so that a bar always stands on whole pixels around the same middle.
fn bar_height(now: f64, period: f64) -> i32 {
    let turn = (now / period).rem_euclid(2.0);
    let part = if turn < 1.0 { turn } else { 2.0 - turn };
    (BAR_LEAST + 2 * (part * BAR_STEPS) as i32).min(BAR_MOST)
}

pub fn talking(white: TexRect, now: f64) -> impl Iterator<Item = Quad> {
    (0..).zip(BAR_PERIODS).map(move |(index, period)| {
        let height = bar_height(now, period);
        let at = (BARS_AT.0 + index * BAR_STEP, BARS_AT.1 + (BAR_MOST - height) / 2);
        solid(white, at, (BAR_WIDTH, height), BAR_COLOR, u8::MAX)
    })
}

pub fn calling(white: TexRect, now: f64) -> impl Iterator<Item = Quad> {
    (0..).take(DOTS).map(move |index| {
        let is_lit = (now / DOT_PERIOD - f64::from(index) * DOT_DELAY).rem_euclid(1.0) < 0.5;
        let at = (DOTS_AT.0 + index * DOT_STEP, DOTS_AT.1);
        solid(white, at, (DOT_SIZE, DOT_SIZE), DOT_COLOR, if is_lit { u8::MAX } else { DOT_FAINT })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bars_move_inside_their_place_on_whole_pixels() {
        let heights: Vec<_> = (0..200).map(|step| bar_height(f64::from(step) * 0.013, 0.36)).collect();
        assert!(heights.iter().all(|height| (BAR_LEAST..=BAR_MOST).contains(height) && height % 2 == 0));
        assert!(heights.contains(&BAR_LEAST) && heights.contains(&BAR_MOST));
        assert_eq!((talking(TexRect::default(), 1.0).count(), calling(TexRect::default(), 1.0).count()), (4, 3));
    }
}
