use render::Quad;
use serde::Deserialize;

use super::call::solid;
use crate::host::{Ctx, Event, Frame};
use crate::windows::view_panel::{Layer, Panel, has};

const VIEW: &str = "verdict";
const TITLE: &str = "verdict_title";
const BACK: &str = "verdict_back";
const REASON: &str = "verdict_reason";
const MESSAGE: &str = "verdict_message";
const NOTE: &str = "verdict_note";
const COUNT: &str = "verdict_count";
const BUTTON: &str = "verdict_button";
const TIME: &str = "verdict_time";
const TIME_SIZE: (i32, i32) = (386, 4);
const TIME_COLOR: u32 = 0x37_7998;
const READ_LABEL: &str = "Entendi";
const CLOSE_LABEL: &str = "Fechar agora";

/// A decision of the team about this player, with its texts ready to read.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Verdict {
    pub id: u32,
    #[serde(rename = "titulo")]
    pub title: String,
    #[serde(rename = "volta")]
    pub back: String,
    #[serde(rename = "motivo")]
    pub reason: String,
    #[serde(rename = "recado")]
    pub message: Option<String>,
    #[serde(rename = "nota")]
    pub note: String,
    #[serde(rename = "fecha_em")]
    pub closes_in: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Read(u32),
    CloseGame,
}

impl Verdict {
    fn answer(&self) -> Outcome {
        if self.closes_in.is_some() { Outcome::CloseGame } else { Outcome::Read(self.id) }
    }
}

/// The seconds that are left, up to zero, and how much of the bar they fill.
fn left(closes_in: u32, since: f64, now: f64) -> (u32, i32) {
    let left = (f64::from(closes_in) - (now - since)).max(0.0);
    (left.ceil() as u32, (f64::from(TIME_SIZE.0) * left / f64::from(closes_in.max(1))).round() as i32)
}

pub struct Notice {
    verdict: Verdict,
    /// Opens when the hotel is on the screen; the seconds count from before.
    panel: Option<Panel>,
    since: f64,
    told: Option<u32>,
    time: Vec<Quad>,
}

impl Notice {
    pub fn new(verdict: Verdict, now: f64) -> Self {
        Self { verdict, panel: None, since: now, told: None, time: Vec::new() }
    }

    fn open(&self, ctx: &mut Ctx) -> Option<Panel> {
        let Verdict { title, back, reason, message, note, .. } = &self.verdict;
        let label = if self.closes_the_game() { CLOSE_LABEL } else { READ_LABEL };
        let captions = [
            (TITLE, title.clone()),
            (BACK, back.clone()),
            (REASON, format!("Motivo: {reason}")),
            (MESSAGE, message.clone().unwrap_or_default()),
            (NOTE, note.clone()),
            (BUTTON, label.to_owned()),
        ];
        let mut hidden: Vec<_> = captions.iter().filter(|(_, text)| text.is_empty()).map(|(name, _)| *name).collect();
        if !self.closes_the_game() {
            hidden.push(TIME);
        }
        let mut panel = Panel::open_written(ctx, VIEW, Layer::Modal, &captions, &hidden)?;
        panel.window.show("header_button_close", false);
        Some(panel)
    }

    pub fn is_of(&self, id: u32) -> bool {
        self.verdict.id == id
    }

    pub fn closes_the_game(&self) -> bool {
        self.verdict.closes_in.is_some()
    }

    pub fn event(&mut self, ctx: &Ctx, event: &Event) -> Option<Outcome> {
        let path = self.panel.as_mut()?.clicked(&ctx.state.ui, event)?;
        has(&path, BUTTON).then(|| self.verdict.answer())
    }

    pub fn is_over(&self, now: f64) -> bool {
        self.verdict.closes_in.is_some_and(|closes_in| left(closes_in, self.since, now).0 == 0)
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.panel.is_none() && !ctx.state.loading.visible {
            self.panel = self.open(ctx);
        }
        let Some(panel) = &mut self.panel else { return };
        self.time.clear();
        if let Some(closes_in) = self.verdict.closes_in {
            let (seconds, width) = left(closes_in, self.since, ctx.time());
            if self.told.replace(seconds) != Some(seconds) {
                panel.window.caption(COUNT, format!("O jogo fecha em {seconds} s"));
            }
            self.time.push(solid(ctx.state.text.white, (0, 0), (width, TIME_SIZE.1), TIME_COLOR, u8::MAX));
        }
        panel.draw(ctx, frame, &[(TIME, &self.time)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seconds_go_down_to_zero_with_the_bar() {
        assert_eq!(left(20, 100.0, 100.0), (20, 386));
        assert_eq!(left(20, 100.0, 109.5), (11, 203));
        assert_eq!((left(20, 100.0, 120.0), left(20, 100.0, 500.0)), ((0, 0), (0, 0)));
    }

    #[test]
    fn the_button_closes_the_game_only_when_the_player_is_out() {
        let verdict = |closes_in| Verdict {
            id: 7,
            title: String::new(),
            back: String::new(),
            reason: String::new(),
            message: None,
            note: String::new(),
            closes_in,
        };
        assert_eq!((verdict(None).answer(), verdict(Some(20)).answer()), (Outcome::Read(7), Outcome::CloseGame));
    }
}
