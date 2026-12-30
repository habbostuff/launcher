use ui::layout::Node;
use ui::skin::State;

use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::widgets::context_menu::buttons::PAGE_TAG;
use crate::windows::text_within;

const ENTRY: &str = "addition_";
const PAGE: &str = "addition_page";
const CALL: &str = "addition_call";
const HIDE: &str = "addition_hide";
const MUTES: [&str; 2] = ["ignore", "unignore"];
const BUTTON: &str = "button";
const LABEL: &str = "label";
const LABEL_STYLE: &str = "u_regular";
const LABEL_SIZE: &str = "11";
const LABEL_ROOM: i32 = 92;
const ICONS: [&str; 2] = ["icon", "icon_vip"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOwner {
    Unit(i32),
    Furni(i32),
    Friend(i32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FriendMenu {
    pub friend: i32,
    pub beside: ui::skin::Rect,
}

#[derive(Debug, Default)]
pub struct MenuAdditions {
    owner: Option<MenuOwner>,
    labels: Vec<String>,
    page: Option<(MenuOwner, String)>,
    call: Option<(MenuOwner, String)>,
    hide: Option<(MenuOwner, String)>,
}

fn is_plain(item: &Node) -> bool {
    let button = item.children.iter().find(|child| &*child.name == BUTTON);
    button.is_some_and(|button| button.children.iter().any(|child| &*child.name == LABEL)) && !item.name.starts_with(ENTRY)
}

fn is_underlined(item: &Node) -> bool {
    item.find(LABEL).is_some_and(|label| label.var("underline") == Some("true"))
}

pub fn menu_label(ui: &UiContent, text: &mut TextCache, label: String) -> String {
    let mut node = Node { kind: "text".into(), caption: label, ..Node::default() };
    node.vars.insert("text_style".into(), LABEL_STYLE.into());
    node.vars.insert("font_size".into(), LABEL_SIZE.into());
    text_within(ui, text, &node, LABEL_ROOM)
}

impl MenuAdditions {
    pub fn set(&mut self, owner: MenuOwner, labels: Vec<String>) {
        (self.owner, self.labels) = (Some(owner), labels);
    }

    pub fn clear(&mut self) -> Option<MenuOwner> {
        self.labels.clear();
        self.owner.take()
    }

    pub fn set_page(&mut self, page: Option<(MenuOwner, String)>) {
        self.page = page;
    }

    pub fn set_call(&mut self, call: Option<(MenuOwner, String)>) {
        self.call = call;
    }

    pub fn set_hide(&mut self, hide: Option<(MenuOwner, String)>) {
        self.hide = hide;
    }

    pub fn labels(&self, owner: MenuOwner) -> &[String] {
        if self.owner == Some(owner) { &self.labels } else { &[] }
    }

    pub fn write(&self, owner: MenuOwner, list: &mut Node) {
        Self::remove(list);
        let plain = || list.children.iter().filter(|item| is_plain(item));
        let Some(template) = plain().find(|item| !is_underlined(item)).or_else(|| plain().next()).cloned() else { return };
        let own = |entry: &'_ Option<(MenuOwner, String)>| entry.as_ref().filter(|(of, _)| *of == owner).map(|(_, label)| label.clone());
        let page = own(&self.page).map(|label| (PAGE.to_owned(), label));
        let call = own(&self.call).map(|label| (CALL.to_owned(), label));
        let entries = self.labels(owner).iter().enumerate().map(|(index, label)| (format!("{ENTRY}{index}"), label.clone()));
        let mut above: Vec<_> = page.into_iter().chain(call).chain(entries).collect();
        let mutes = list.children.iter().rposition(|item| MUTES.contains(&&*item.name));
        let hide = own(&self.hide).map(|label| (HIDE.to_owned(), label));
        let beside = match mutes {
            Some(at) => hide.map(|hide| (at + 1 + above.len(), hide)),
            None => {
                above.extend(hide);
                None
            }
        };
        for (at, (name, label)) in above.into_iter().enumerate().chain(beside) {
            let mut item = template.clone();
            item.name = name.into();
            item.visible = true;
            if let Some(button) = item.children.iter_mut().find(|child| &*child.name == BUTTON) {
                button.state = State::Default;
                if Self::is_page(&item.name) || Self::is_call(&item.name) {
                    button.tags = [PAGE_TAG.into()].into();
                }
                for part in &mut button.children {
                    if &*part.name == LABEL {
                        part.caption.clone_from(&label);
                    } else if ICONS.contains(&&*part.name) {
                        part.visible = false;
                    }
                }
            }
            list.children.insert(at, item);
        }
    }

    pub fn remove(list: &mut Node) {
        list.children.retain(|item| !item.name.starts_with(ENTRY));
    }

    pub fn entry(button: &str) -> Option<usize> {
        button.strip_prefix(ENTRY)?.parse().ok()
    }

    pub fn is_page(button: &str) -> bool {
        button == PAGE
    }

    pub fn is_call(button: &str) -> bool {
        button == CALL
    }

    pub fn is_hide(button: &str) -> bool {
        button == HIDE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str) -> Node {
        let label = Node { name: LABEL.into(), caption: "Trade".into(), ..Node::default() };
        let button = Node { name: BUTTON.into(), state: State::Disabled, children: vec![label], ..Node::default() };
        Node { name: name.into(), visible: false, children: vec![button], ..Node::default() }
    }

    #[test]
    fn entries_look_like_the_others_and_only_appear_in_their_menu() {
        let mut list = Node { children: vec![item("trade")], ..Node::default() };
        let mut additions = MenuAdditions::default();
        additions.set(MenuOwner::Unit(3), vec!["Copy the look".into(), "Hide".into()]);
        for _ in 0..2 {
            additions.write(MenuOwner::Unit(3), &mut list);
            assert_eq!(list.children.len(), 3);
        }
        let first = &list.children[0];
        assert_eq!((MenuAdditions::entry(&first.name), first.visible, first.children[0].state), (Some(0), true, State::Default));
        assert_eq!(first.children[0].children[0].caption, "Copy the look");
        additions.write(MenuOwner::Unit(4), &mut list);
        assert_eq!((list.children.len(), MenuAdditions::entry("trade")), (1, None));
    }

    #[test]
    fn the_page_goes_first_and_outlives_the_entries_of_the_plugins() {
        let mut list = Node { children: vec![item("trade")], ..Node::default() };
        let mut additions = MenuAdditions::default();
        let owner = MenuOwner::Unit(3);
        additions.set_page(Some((owner, "Page".into())));
        additions.set(owner, vec!["Hide".into()]);
        additions.write(owner, &mut list);
        let names = |list: &Node| list.children.iter().map(|item| item.name.to_string()).collect::<Vec<_>>();
        assert_eq!(names(&list), ["addition_page", "addition_0", "trade"]);
        assert!(MenuAdditions::is_page("addition_page") && MenuAdditions::entry("addition_page").is_none());
        assert_eq!(additions.clear(), Some(owner));
        additions.write(owner, &mut list);
        assert_eq!(names(&list), ["addition_page", "trade"]);
        additions.set_page(None);
        additions.write(owner, &mut list);
        assert_eq!(names(&list), ["trade"]);
    }

    #[test]
    fn the_call_goes_right_below_the_page_and_looks_like_it() {
        let mut list = Node { children: vec![item("trade")], ..Node::default() };
        let mut additions = MenuAdditions::default();
        let owner = MenuOwner::Unit(3);
        additions.set_page(Some((owner, "Page".into())));
        additions.set_call(Some((owner, "Call".into())));
        additions.set(owner, vec!["Copy the look".into()]);
        additions.write(owner, &mut list);
        let names: Vec<_> = list.children.iter().map(|item| item.name.to_string()).collect();
        assert_eq!(names, ["addition_page", "addition_call", "addition_0", "trade"]);
        assert_eq!(list.children[0].children[0].tags, list.children[1].children[0].tags);
        assert!(MenuAdditions::is_call("addition_call") && MenuAdditions::entry("addition_call").is_none());
    }

    #[test]
    fn hiding_goes_right_after_muting_or_first_where_nobody_is_muted() {
        let mut list = Node { children: ["friend", "ignore", "unignore", "trade"].map(item).into(), ..Node::default() };
        let mut additions = MenuAdditions::default();
        let owner = MenuOwner::Unit(3);
        additions.set_page(Some((owner, "Page".into())));
        additions.set_hide(Some((owner, "Hide".into())));
        let names = |list: &Node| list.children.iter().map(|item| item.name.to_string()).collect::<Vec<_>>();
        for _ in 0..2 {
            additions.write(owner, &mut list);
            assert_eq!(names(&list), ["addition_page", "friend", "ignore", "unignore", "addition_hide", "trade"]);
        }
        let mut own = Node { children: vec![item("dance")], ..Node::default() };
        additions.write(owner, &mut own);
        assert_eq!(names(&own), ["addition_page", "addition_hide", "dance"]);
        assert!(MenuAdditions::is_hide("addition_hide") && MenuAdditions::entry("addition_hide").is_none());
    }
}
