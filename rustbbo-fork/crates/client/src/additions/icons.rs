pub const RADIO: u32 = u32::MAX;
pub const CALL: u32 = u32::MAX - 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolbarAddition {
    pub id: u32,
    pub image: String,
    pub tip: String,
    pub count: u32,
    pub is_active: bool,
}

#[derive(Debug, Default)]
pub struct ToolbarAdditions {
    radio: Option<ToolbarAddition>,
    call: Option<ToolbarAddition>,
    plugins: Vec<ToolbarAddition>,
    shown: Vec<ToolbarAddition>,
    revision: u32,
}

impl ToolbarAdditions {
    pub fn set(&mut self, plugins: Vec<ToolbarAddition>) {
        if self.plugins != plugins {
            self.plugins = plugins;
            self.show();
        }
    }

    pub fn set_radio(&mut self, radio: Option<ToolbarAddition>) {
        if self.radio != radio {
            self.radio = radio;
            self.show();
        }
    }

    pub fn set_call(&mut self, call: Option<ToolbarAddition>) {
        if self.call != call {
            self.call = call;
            self.show();
        }
    }

    fn show(&mut self) {
        self.shown = self.radio.iter().chain(&self.call).chain(&self.plugins).cloned().collect();
        self.revision += 1;
    }

    pub fn icons(&self) -> &[ToolbarAddition] {
        &self.shown
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addition(id: u32) -> ToolbarAddition {
        ToolbarAddition { id, image: String::new(), tip: String::new(), count: 0, is_active: false }
    }

    #[test]
    fn the_radio_and_the_plugins_do_not_erase_each_other() {
        let mut toolbar = ToolbarAdditions::default();
        toolbar.set_radio(Some(addition(RADIO)));
        toolbar.set(vec![addition(1)]);
        let ids = |toolbar: &ToolbarAdditions| toolbar.icons().iter().map(|icon| icon.id).collect::<Vec<_>>();
        assert_eq!(ids(&toolbar), [RADIO, 1]);
        toolbar.set_call(Some(addition(CALL)));
        assert_eq!(ids(&toolbar), [RADIO, CALL, 1], "the call stands beside the radio");
        toolbar.set_call(None);
        toolbar.set(Vec::new());
        assert_eq!(ids(&toolbar), [RADIO]);
        let revision = toolbar.revision();
        toolbar.set_radio(Some(addition(RADIO)));
        assert_eq!(toolbar.revision(), revision, "nothing changed, nothing is drawn again");
        toolbar.set_radio(None);
        assert!(toolbar.icons().is_empty());
    }
}
