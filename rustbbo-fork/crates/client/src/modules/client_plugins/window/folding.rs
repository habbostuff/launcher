use ui::animation::Tween;
use ui::animation::easing::{Easing, lerp};
use ui::layout::Node;

use super::strip::{FIXED_CELLS, FOLDED, GROUND, PADDING, PILE, SHINE_INSET};

const CLOSING_MS: f64 = 260.0;
const OPENING_MS: f64 = 320.0;
const FADES_FROM: f64 = 0.6;
const FADES_FOR: f64 = 0.3;
const LOWERS_FROM: f64 = 0.55;
const SINKS_FOR: f64 = 0.35;

#[derive(Debug, Default)]
pub struct Spread {
    size: (i32, i32),
    above: i32,
    top: i32,
    cells: Vec<i32>,
}

impl Spread {
    pub fn of(root: &Node) -> Option<Self> {
        let bar = root.children.first()?;
        let [_, _, row] = &bar.children.first()?.children[..] else { return None };
        let cells = row.children.iter().map(|cell| cell.rect.x).collect();
        Some(Self { size: (bar.rect.w, bar.rect.h), above: bar.rect.y, top: row.rect.y, cells })
    }

    pub fn height(&self) -> i32 {
        self.size.1
    }

    pub fn sized<'n>(&self, bar: &'n mut Node, (width, height): (i32, i32)) -> Option<&'n mut Node> {
        (bar.rect.w, bar.rect.h) = (width, height);
        let plate = bar.children.first_mut()?;
        (plate.rect.w, plate.rect.h) = (width, height);
        let [back, shine, row] = &mut plate.children[..] else { return None };
        (back.rect.w, back.rect.h) = (width, height);
        shine.rect.w = width - 2 * SHINE_INSET;
        row.rect.y = self.top + (height - self.size.1) / 2;
        Some(row)
    }

    pub fn cells<'n>(&self, row: &'n mut Node) -> impl Iterator<Item = (&'n mut Node, i32)> {
        row.children.iter_mut().zip(&self.cells).skip(FIXED_CELLS).map(|(cell, &home)| (cell, home))
    }
}

#[derive(Debug)]
pub struct Folding {
    tween: Tween,
    folded: f64,
    at: f64,
    spread: Option<Spread>,
}

fn part(value: f64, from: f64, long: f64) -> f64 {
    ((value - from) / long).clamp(0.0, 1.0)
}

fn between(from: i32, to: i32, part: f64) -> i32 {
    lerp(f64::from(from), f64::from(to), part).round() as i32
}

impl Folding {
    pub fn closing(folded: f64, now: f64) -> Self {
        Self::towards(Tween::new(folded, 1.0, CLOSING_MS).with_easing(Easing::EaseInOut), folded, now)
    }

    pub fn opening(folded: f64, now: f64) -> Self {
        Self::towards(Tween::new(folded, 0.0, OPENING_MS), folded, now)
    }

    fn towards(tween: Tween, folded: f64, at: f64) -> Self {
        Self { tween, folded, at, spread: None }
    }

    pub fn folded(&self) -> f64 {
        self.folded
    }

    pub fn advance(&mut self, now: f64) -> bool {
        let elapsed_ms = (now - self.at) * 1000.0;
        self.at = now;
        let (folded, is_over) = self.tween.advance(elapsed_ms);
        self.folded = folded;
        is_over
    }

    pub fn measure(&mut self, root: &Node) {
        self.spread = Spread::of(root);
    }

    pub fn shape(&self, root: &mut Node) {
        let Some(spread) = &self.spread else { return };
        let (width, height) = (
            between(spread.size.0, FOLDED.0, self.folded),
            between(spread.size.1, FOLDED.1, part(self.folded, LOWERS_FROM, 1.0 - LOWERS_FROM)),
        );
        let sunk = part(self.folded, 0.0, SINKS_FOR);
        let above = between(spread.above, 0, sunk);
        let mut whole = width;
        let [bar, ears @ ..] = &mut root.children[..] else { return };
        for ear in ears {
            ear.blend = 1.0 - sunk as f32;
            if sunk < 1.0 {
                whole = whole.max(ear.rect.w);
            }
        }
        bar.rect.y = above;
        if let Some(row) = spread.sized(bar, (width, height)) {
            self.gather(spread, row, width);
        }
        (root.rect.w, root.rect.h) = (whole, above + height);
    }

    fn gather(&self, spread: &Spread, row: &mut Node, width: i32) {
        for ground in row.children.iter_mut().take(FIXED_CELLS).flat_map(|cell| &mut cell.children).filter(|part| part.has_tag(GROUND)) {
            ground.visible = self.folded <= 0.0;
        }
        let blend = 1.0 - part(self.folded, FADES_FROM, FADES_FOR) as f32;
        for (cell, home) in spread.cells(row) {
            cell.rect.x = home.min((width - PADDING - cell.rect.w).max(PILE));
            cell.blend = blend;
        }
    }
}

#[cfg(test)]
pub mod tests {
    use ui::skin::Rect;

    use super::*;

    pub fn strip() -> Node {
        let at = |x, w, h| Node { rect: Rect::new(x, 0, w, h), ..Node::default() };
        let row = Node { children: (0..6).map(|cell| at(6 + cell * 43, 40, 40)).collect(), ..at(0, 300, 52) };
        let plate = Node { children: vec![at(0, 300, 52), at(4, 292, 1), row], ..at(0, 300, 52) };
        let bar = Node { rect: Rect::new(0, 22, 300, 52), children: vec![plate], ..Node::default() };
        Node { children: vec![bar, at(0, 120, 30)], ..at(0, 300, 74) }
    }

    fn cells(strip: &Node) -> &[Node] {
        &strip.children[0].children[0].children[2].children
    }

    fn places(strip: &Node) -> Vec<i32> {
        cells(strip).iter().map(|cell| cell.rect.x).collect()
    }

    #[test]
    fn the_slots_are_gathered_and_come_back_to_their_places() {
        let mut node = strip();
        let homes = places(&node);
        let mut folding = Folding::closing(0.0, 0.0);
        folding.measure(&node);
        assert!(!folding.advance(CLOSING_MS / 2000.0));
        folding.shape(&mut node);
        let half = places(&node);
        assert!(node.rect.w < 300 && node.rect.w > FOLDED.0 && half[5] < homes[5] && half[..2] == homes[..2]);
        assert!(folding.advance(1.0));
        folding.shape(&mut node);
        assert_eq!(((node.rect.w, node.rect.h), cells(&node)[5].blend), (FOLDED, 0.0));
        let mut folding = Folding { spread: folding.spread, ..Folding::opening(1.0, 1.0) };
        assert!(folding.advance(2.0));
        folding.shape(&mut node);
        assert_eq!(node.children[1].blend, 1.0);
        assert_eq!((places(&node), node.rect.w, node.rect.h, cells(&node)[5].blend), (homes, 300, 74, 1.0));
    }

    #[test]
    fn a_fold_that_changes_its_mind_goes_on_from_where_it_was() {
        let mut closing = Folding::closing(0.0, 0.0);
        closing.advance(0.13);
        let half = closing.folded();
        assert!(half > 0.0 && half < 1.0);
        let mut opening = Folding::opening(half, 0.13);
        opening.advance(0.14);
        assert!(opening.folded() < half);
    }
}
