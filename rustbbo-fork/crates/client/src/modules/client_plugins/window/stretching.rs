use ui::animation::Tween;
use ui::layout::Node;

use super::folding::Spread;
use super::strip::PADDING;

const STRETCHES_MS: f64 = 200.0;

#[derive(Debug)]
pub struct Stretching {
    tween: Tween,
    width: f64,
    at: f64,
    spread: Option<Spread>,
}

impl Stretching {
    pub fn new((from, to): (i32, i32), root: &Node, now: f64) -> Self {
        let (from, to) = (f64::from(from), f64::from(to));
        Self { tween: Tween::new(from, to, STRETCHES_MS), width: from, at: now, spread: Spread::of(root) }
    }

    pub fn advance(&mut self, now: f64) -> bool {
        let elapsed_ms = (now - self.at) * 1000.0;
        self.at = now;
        let (width, is_over) = self.tween.advance(elapsed_ms);
        self.width = width;
        is_over
    }

    pub fn shape(&self, root: &mut Node) {
        let Some(spread) = &self.spread else { return };
        let width = self.width.round() as i32;
        let [bar, ears @ ..] = &mut root.children[..] else { return };
        let whole = ears.iter().map(|ear| ear.rect.w).fold(width, i32::max);
        if let Some(row) = spread.sized(bar, (width, spread.height())) {
            for (cell, home) in spread.cells(row) {
                let hidden = (home + cell.rect.w - (width - PADDING)).clamp(0, cell.rect.w);
                cell.rect.x = home - hidden;
                cell.blend = 1.0 - hidden as f32 / cell.rect.w.max(1) as f32;
            }
        }
        root.rect.w = whole;
    }
}

#[cfg(test)]
mod tests {
    use super::super::folding::tests::strip;
    use super::*;

    #[test]
    fn what_is_new_comes_out_while_the_bar_grows() {
        let mut node = strip();
        let last = |node: &Node| node.children[0].children[0].children[2].children[5].clone();
        let home = last(&node).rect.x;
        let mut stretching = Stretching::new((230, 300), &node, 0.0);
        stretching.shape(&mut node);
        assert!(node.rect.w == 230 && last(&node).rect.x < home && last(&node).blend < 1.0);
        assert!(!stretching.advance(0.05) && stretching.advance(1.0));
        stretching.shape(&mut node);
        assert_eq!((node.rect.w, last(&node).rect.x, last(&node).blend), (300, home, 1.0));
    }
}
