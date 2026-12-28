//! The menu bar of macOS and its keys.

use gpui::MenuItem;

use super::{new_year::eve, *};

impl Party {
    fn is_open(&self) -> bool {
        !self.cx.windows().is_empty()
    }

    /// Chooses an item in the menu bar, as with the mouse.
    fn choose_in_menu(&mut self, name: &str) {
        let action = self.cx.update(|_, cx| {
            let items = cx.get_menus().unwrap().into_iter().flat_map(|it| it.items);
            let mut actions = items.filter_map(|item| match item {
                MenuItem::Action { name, action, .. } => Some((name, action)),
                _ => None,
            });
            actions.find(|(it, _)| it.as_ref() == name).unwrap().1
        });
        self.cx
            .update(|window, cx| window.dispatch_action(action, cx));
        self.cx.run_until_parked();
    }
}

/// What leads to a screen from the picker.
type Go = fn(&mut Party);

/// Goes to one screen after the other, each time in a new app.
fn on_each_screen(check: impl Fn(&str, Party)) {
    let screens: [(&str, Go); 8] = [
        ("picker", |_| {}),
        ("stage", |party| party.sing("Moon")),
        ("song", |party| {
            party.sing("Moon");
            party.press("cmd-i");
            assert!(party.choices().is_some());
        }),
        ("break", |party| {
            party.end_song_before(&["Moon"]);
            assert!(party.sees_break());
        }),
        ("idle", |party| {
            party.leave_alone(IDLE_AFTER);
            assert!(party.is_idle());
        }),
        ("countdown", |party| {
            party.set_time(eve("23:59:55"));
            assert!(party.is_held());
        }),
        ("settings", |party| {
            party.press("cmd-,");
            assert!(party.settings().is_some());
        }),
        ("full screen", |party| {
            party.press(FULL_SCREEN);
            assert!(party.cx.update(|window, _| window.is_fullscreen()));
        }),
    ];
    for (name, go) in screens {
        let mut party = Party::new(two_songs());
        go(&mut party);
        assert!(party.is_open(), "{name}");
        check(name, party);
    }
}

#[test]
fn a_key_ends_the_app_on_every_screen() {
    on_each_screen(|screen, mut party| {
        party.press("cmd-q");
        assert!(!party.is_open(), "{screen}");
    });
}

#[test]
fn a_key_closes_the_window_on_every_screen() {
    on_each_screen(|screen, mut party| {
        party.press("cmd-w");
        assert!(!party.is_open(), "{screen}");
    });
}

#[test]
fn everything_is_there_again_after_the_key_that_ends_the_app() {
    let mut party = Party::new(four_songs());
    party.sing("Moon");
    party.press("up up");
    party.add_to_queue(&["Star", "Rain"]);
    party.press("cmd-q");
    assert!(!party.is_open());
    let Party {
        cx, window, folder, ..
    } = party;
    drop(window);
    drop(cx);

    let mut party = Party::start(folder, None, Arc::default());
    assert_eq!(party.queue(), ["Moon", "Star", "Rain"]);
    party.press("cmd-right");
    party.wait_for("Moon");
    assert_eq!(party.song_settings().unwrap().key, 2);
}

#[test]
fn the_menus_have_their_items_and_keys() {
    let mut party = Party::new(two_songs());
    let menus = party.cx.update(|window, cx| {
        let os = cx.platform_info().os;
        let shown = |item| match item {
            MenuItem::Action { name, action, .. } => {
                assert!(window.is_action_available(action.as_ref(), cx), "{name}");
                let key = window.highest_precedence_binding_for_action(action.as_ref());
                let key = key.map(|key| key.keystrokes()[0].inner().unparse(os));
                Some((name.to_string(), key.unwrap_or_default()))
            }
            _ => None,
        };
        let menus = cx.get_menus().unwrap().into_iter();
        menus
            .map(|menu| {
                let items: Vec<_> = menu.items.into_iter().filter_map(shown).collect();
                (menu.name.to_string(), items)
            })
            .collect::<Vec<_>>()
    });
    let expected: [(&str, &[(&str, &str)]); 3] = [
        (
            "Qaraoke",
            &[
                ("เกี่ยวกับ Qaraoke", ""),
                ("ตั้งค่า…", "cmd-,"),
                ("ซ่อน Qaraoke", "cmd-h"),
                ("ซ่อนแอปอื่น", "alt-cmd-h"),
                ("แสดงทั้งหมด", ""),
                ("ออกจาก Qaraoke", "cmd-q"),
            ],
        ),
        ("มุมมอง", &[("เต็มจอ", "ctrl-cmd-f")]),
        ("หน้าต่าง", &[("ย่อ", "cmd-m"), ("ปิด", "cmd-w")]),
    ];
    let expected = expected.map(|(menu, items)| {
        let items = items.iter();
        let items = items.map(|(name, key)| ((*name).to_owned(), (*key).to_owned()));
        (menu.to_owned(), items.collect::<Vec<_>>())
    });
    assert_eq!(menus, expected);
}

#[test]
fn the_menu_does_what_the_keys_do() {
    let mut party = Party::new(two_songs());
    party.choose_in_menu("ตั้งค่า…");
    assert!(party.settings().is_some());
    party.choose_in_menu("ตั้งค่า…");
    assert!(party.settings().is_none());

    // The idle screen would still be there after the settings.
    party.leave_alone(IDLE_AFTER);
    assert!(party.is_idle());
    party.choose_in_menu("ตั้งค่า…");
    assert!(party.settings().is_some() && !party.is_idle());

    party.choose_in_menu("เต็มจอ");
    assert!(party.cx.update(|window, _| window.is_fullscreen()));
    party.choose_in_menu("ออกจาก Qaraoke");
    assert!(!party.is_open());
}

#[test]
fn the_key_for_the_settings_acts_once_however_long_it_is_held_down() {
    let mut party = Party::new(two_songs());
    party.hold_down("cmd-,");
    assert!(party.settings().is_some());
    party.hold_down("cmd-,");
    assert!(party.settings().is_none());
}
