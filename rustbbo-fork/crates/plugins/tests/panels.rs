use plugins::prelude::*;
use plugins::testing::Client;

#[plugin]
struct Notes;

#[actions]
impl Notes {
    #[panel(Page::Friends, "Notes")]
    fn friends(&mut self, ui: &mut Ui) {
        ui.text("Of your friends");
    }

    #[panel(Page::Profile, "Notes")]
    fn profile(&mut self, ui: &mut Ui, user: User) {
        ui.text(format!("Of {}", user.name));
    }

    #[panel(Panel::Pet, "Notes")]
    fn pet(&mut self, ui: &mut Ui, pet: Pet) {
        ui.text(format!("Of {}", pet.name));
    }
}

#[test]
fn a_panel_of_a_window_is_there_while_it_is_open() {
    let mut client = Client::with(Notes);
    assert!(!client.is_open(Notes::FRIENDS));
    client.open_page(Page::Friends);
    assert!(client.is_open(Notes::FRIENDS) && !client.is_open(Notes::PROFILE));
    client.close_page(Page::Friends);
    assert!(!client.is_open(Notes::FRIENDS));
    client.open_page(Page::Profile);
    assert!(client.is_open(Notes::PROFILE));
}

#[test]
fn a_pet_has_its_panel() {
    let mut client = Client::with(Notes);
    let pet = client.room_has_pet("Mochi");
    client.click(&pet);
    assert!(client.is_open(Notes::PET));
    assert!(client.open_on(Notes::PET, &pet).shows("Of Mochi"));
}
