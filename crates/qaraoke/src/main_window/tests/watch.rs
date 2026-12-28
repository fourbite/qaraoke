//! Songs that come and go while the app is open.

use super::*;

impl super::Party {
    fn wait_for_looks(&mut self) {
        let window = self.window.clone();
        self.cx
            .read(|cx| window.read(cx).host.read(cx).wait_for_looks());
    }

    fn remove_song(&self, title: &str) {
        fs::remove_file(self.folder.songs().join(title).with_extension("kar")).unwrap();
    }
}

#[test]
fn a_song_that_is_put_into_the_folder_is_there_without_a_word() {
    let folder = Folder::new();
    folder.add_song("One", "A", 1000);
    let mut party = Party::new(folder);
    party.press("escape");
    let notice = party.notice();
    party.folder.add_song("Two", "B", 1000);
    party.wait_until(|party| party.titles() == ["One", "Two"]);
    assert_eq!(party.notice(), notice);

    party.remove_song("One");
    party.wait_until(|party| party.titles() == ["Two"]);
}

#[test]
fn the_folder_is_looked_at_when_the_window_comes_to_the_front() {
    let folder = Folder::new();
    folder.add_song("One", "A", 1000);
    folder.add_song("Two", "B", 1000);
    let mut party = Party::new(folder);
    party.cx.deactivate_window();
    // Until just after a look by the clock.
    party.cx.advance_clock(ms(3000));
    party.wait_for_looks();
    party.cx.advance_clock(ms(200));
    assert_eq!(party.titles(), ["One", "Two"]);

    party.remove_song("One");
    party.wait_for_looks();
    party.cx.advance_clock(ms(200));
    assert_eq!(party.titles(), ["One", "Two"]);

    party.cx.update(|window, _| window.activate_window());
    party.cx.run_until_parked();
    party.wait_for_looks();
    party.cx.advance_clock(ms(200));
    assert_eq!(party.titles(), ["Two"]);
}
