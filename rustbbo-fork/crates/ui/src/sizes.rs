use crate::desktop::WindowId;

#[derive(Debug, Clone, Default)]
pub struct Sizes(Vec<(WindowId, (i32, i32))>);

impl Sizes {
    pub fn ask(&mut self, window: WindowId, size: (i32, i32)) {
        self.0.retain(|(asked, _)| *asked != window);
        self.0.push((window, size));
    }

    pub fn take(&mut self, window: WindowId) -> Option<(i32, i32)> {
        let at = self.0.iter().position(|(asked, _)| *asked == window)?;
        Some(self.0.swap_remove(at).1)
    }
}
