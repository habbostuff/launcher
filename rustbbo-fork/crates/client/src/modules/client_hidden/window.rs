use ui::layout::Node;

use crate::host::{Ctx, Event, Frame, State};
use crate::session::hidden::HiddenPerson;
use crate::windows::lists;
use crate::windows::view_panel::{Layer, Panel, has, is_close, template};

const VIEW: &str = "hidden_window";
const PARTS: &str = "hidden_parts";
const ROW: &str = "hidden_row";
const ROWS: &str = "hidden_rows";
const NOBODY: &str = "hidden_nobody";
const NAME: &str = "hidden_name";
const BUTTON: &str = "hidden_show";
const PERSON: &str = "person_";
const PLACE: (i32, i32) = (20, 90);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Show(i32),
}

impl Click {
    fn of(path: &[String]) -> Option<Self> {
        if is_close(path) {
            return Some(Self::Close);
        }
        let person = path.iter().find_map(|name| name.strip_prefix(PERSON)?.parse().ok())?;
        has(path, BUTTON).then_some(Self::Show(person))
    }
}

pub struct HiddenWindow {
    panel: Panel,
    row: Node,
    written: Option<u32>,
}

fn row(template: &Node, person: &HiddenPerson) -> Node {
    let mut row = template.clone();
    row.name = format!("{PERSON}{}", person.id).into();
    if let Some(name) = row.find_mut(NAME) {
        name.caption.clone_from(&person.name);
    }
    row
}

impl HiddenWindow {
    pub fn open(ctx: &mut Ctx) -> Option<Self> {
        let row = template(ctx.state, PARTS)?.find(ROW)?.clone();
        let panel = Panel::open(ctx, VIEW, Layer::Window)?.measured().at(PLACE);
        Some(Self { panel, row, written: None })
    }

    pub fn event(&mut self, state: &State, event: &Event) -> Option<Click> {
        Click::of(&self.panel.clicked(&state.ui, event)?)
    }

    fn write(&mut self, state: &State) {
        let people = state.hidden.people();
        if let Some(list) = lists::items_mut(&mut self.panel.window.root, ROWS) {
            list.children = people.iter().map(|person| row(&self.row, person)).collect();
        }
        self.panel.window.show(NOBODY, people.is_empty());
        self.panel.window.arrange();
        let (x, y) = state.ui.mouse;
        self.panel.window.hover(x, y, false);
        self.written = Some(state.hidden.revision());
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.written != Some(ctx.state.hidden.revision()) {
            self.write(ctx.state);
        }
        self.panel.draw(ctx, frame, &[]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_button_of_a_row_shows_somebody_again() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(Click::of(&path(&["hidden_rows", "person_77", "hidden_show"])), Some(Click::Show(77)));
        assert_eq!(Click::of(&path(&["hidden_rows", "person_77", "hidden_name"])), None);
        assert_eq!(Click::of(&path(&["header_button_close"])), Some(Click::Close));
    }
}
