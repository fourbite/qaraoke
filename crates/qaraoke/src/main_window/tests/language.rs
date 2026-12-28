//! The interface in Thai and English.

use super::*;

#[test]
fn a_change_of_the_language_shows_at_once_during_a_song() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.press("up");
    assert_eq!(party.value().as_deref(), Some("คีย์ +1"));
    party.select_setting("ไทย");
    party.press("right");
    assert_eq!(party.selected_setting().as_deref(), Some("English"));
    assert_eq!(party.value().as_deref(), Some("Key +1"));
}
