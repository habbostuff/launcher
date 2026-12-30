use plugins::ui::{Change, Kind, Touch, number_text};

use super::Board;
use super::fields::stepped;

const DELAY: f64 = 0.4;
const SLOW: f64 = 0.08;
const QUICK: f64 = 0.03;
const SLOW_STEPS: u32 = 12;
const LONGEST_ANSWER: f64 = 1.5;
const SAME: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Held { arrow: u32, next: Option<f64>, steps: u32 },
    Left { until: Option<f64> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spin {
    pub id: u32,
    from: f64,
    told: f64,
    value: f64,
    phase: Phase,
}

impl Spin {
    fn tell(&mut self) -> Option<Touch> {
        let is_new = self.value != self.told;
        self.told = self.value;
        is_new.then_some(Touch { id: self.id, change: Change::Number(self.value) })
    }

    fn is_answered(&self, shown: f64) -> bool {
        let is_on_the_way = shown >= self.from.min(self.value) && shown <= self.from.max(self.value);
        (shown - self.value).abs() < SAME || !is_on_the_way
    }
}

impl Board {
    fn number(&self, id: u32) -> Option<(&Kind, f64)> {
        let kind = &self.find(id).filter(|widget| widget.is_enabled)?.kind;
        if let Kind::Number { value, .. } = kind { Some((kind, *value)) } else { None }
    }

    pub(super) fn spun_text(&self, id: u32) -> Option<String> {
        let spin = self.spin.filter(|spin| spin.id == id)?;
        let (Kind::Number { decimals, .. }, _) = self.number(id)? else { return None };
        Some(number_text(spin.value, *decimals))
    }

    pub(super) fn hold(&mut self, id: u32, arrow: u32) {
        let Some((_, shown)) = self.number(id) else { return };
        let mut before = self.spin.take();
        if let Some(mut other) = before.take_if(|spin| spin.id != id) {
            self.finished = other.tell();
        }
        let phase = Phase::Held { arrow, next: None, steps: 0 };
        let spin = before.map_or(Spin { id, from: shown, told: shown, value: shown, phase }, |spin| Spin { phase, ..spin });
        let value = self.drafted(id).unwrap_or(spin.value);
        let Some((kind, _)) = self.number(id) else { return };
        self.spin = Some(Spin { value: stepped(kind, value, arrow), ..spin });
    }

    pub(super) fn let_go(&mut self) {
        if let Some(Spin { phase: phase @ Phase::Held { .. }, .. }) = &mut self.spin {
            *phase = Phase::Left { until: None };
        }
    }

    pub(super) fn expect(&mut self, id: u32, value: f64) {
        if let Some((_, from)) = self.number(id) {
            self.spin = Some(Spin { id, from, told: value, value, phase: Phase::Left { until: None } });
        }
    }

    pub(super) fn spun(&mut self, now: f64) -> Option<Touch> {
        let mut spin = self.spin.take()?;
        let (kind, shown) = self.number(spin.id)?;
        let mut told = None;
        match &mut spin.phase {
            Phase::Held { next: next @ None, .. } => {
                *next = Some(now + DELAY);
                told = spin.tell();
            }
            Phase::Held { arrow, next: Some(next), steps } => {
                if now >= *next {
                    spin.value = stepped(kind, spin.value, *arrow);
                    *steps += 1;
                    *next = now + if *steps < SLOW_STEPS { SLOW } else { QUICK };
                }
            }
            Phase::Left { until } => {
                let is_late = now >= *until.get_or_insert(now + LONGEST_ANSWER);
                told = spin.tell();
                if told.is_none() && (is_late || spin.is_answered(shown)) {
                    return None;
                }
            }
        }
        self.spin = Some(spin);
        told
    }
}

#[cfg(test)]
mod tests {
    use plugins::ui::Widget;

    use super::*;

    const X: u32 = 3;
    const FRAME: f64 = 1.0 / 60.0;

    fn board(value: f64) -> Board {
        let kind = Kind::Number { label: String::new(), value, least: 0.0, most: 40.0, decimals: 0, step: 1.0 };
        Board { widgets: vec![Widget::new(X, kind)], ..Board::new() }
    }

    fn run(board: &mut Board, clock: &mut f64, time: f64) -> Vec<Change> {
        let end = *clock + time;
        let mut told = Vec::new();
        while *clock < end {
            *clock += FRAME;
            told.extend(board.spun(*clock).map(|touch| touch.change));
        }
        told
    }

    fn answer(board: &mut Board, number: f64) {
        let Kind::Number { value, .. } = &mut board.widgets[0].kind else { panic!("a number") };
        *value = number;
    }

    #[test]
    fn a_click_is_told_at_once() {
        let (mut board, mut clock) = (board(5.0), 0.0);
        for told in [6.0, 7.0, 8.0] {
            board.hold(X, 0);
            assert_eq!(run(&mut board, &mut clock, FRAME), [Change::Number(told)]);
            board.let_go();
            assert_eq!(run(&mut board, &mut clock, 0.1), []);
        }
        board.hold(X, 1);
        board.let_go();
        assert_eq!(run(&mut board, &mut clock, FRAME), [Change::Number(7.0)], "pressed and left in the same frame");
        assert_eq!(run(&mut board, &mut clock, 2.0), []);
        assert_eq!(board.spun_text(X), None, "the hotel did not change it");
    }

    #[test]
    fn an_arrow_that_is_held_tells_where_it_begins_and_where_it_stops() {
        let (mut board, mut clock) = (board(5.0), 0.0);
        board.hold(X, 0);
        assert_eq!(board.spun_text(X).as_deref(), Some("6"));
        assert_eq!(run(&mut board, &mut clock, 1.0), [Change::Number(6.0)]);
        let shown: f64 = board.spun_text(X).expect("its number").parse().expect("a number");
        assert!((8.0..20.0).contains(&shown), "{shown}");
        board.let_go();
        assert_eq!(run(&mut board, &mut clock, 1.0), [Change::Number(shown)]);
        board.hold(X, 0);
        assert_eq!(run(&mut board, &mut clock, 9.0), [Change::Number(shown + 1.0)]);
        assert_eq!(board.spun_text(X).as_deref(), Some("40"));
    }

    #[test]
    fn late_answers_do_not_take_it_back() {
        let (mut board, mut clock) = (board(5.0), 0.0);
        for _ in 0..3 {
            board.hold(X, 0);
            board.let_go();
            run(&mut board, &mut clock, 0.05);
        }
        answer(&mut board, 6.0);
        run(&mut board, &mut clock, 0.05);
        assert_eq!(board.spun_text(X).as_deref(), Some("8"));
        answer(&mut board, 8.0);
        run(&mut board, &mut clock, 0.05);
        assert_eq!(board.spun_text(X), None);
    }

    #[test]
    fn another_answer_is_shown_at_once() {
        let (mut board, mut clock) = (board(6.0), 0.0);
        board.hold(X, 0);
        board.let_go();
        run(&mut board, &mut clock, 0.05);
        answer(&mut board, 0.0);
        run(&mut board, &mut clock, 0.05);
        assert_eq!(board.spun_text(X), None);
    }
}
