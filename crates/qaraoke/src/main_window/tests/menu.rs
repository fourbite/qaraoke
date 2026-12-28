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

/// Without its window the app ends, see `main.rs`.
#[test]
fn both_keys_end_the_app_on_every_screen() {
    for key in ["cmd-q", "cmd-w"] {
        on_each_screen(|screen, mut party| {
            party.press(key);
            assert!(!party.is_open(), "{key}, {screen}");
        });
    }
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

/// The menus, each with the names and the keys of its items.
type Menus = Vec<(String, Vec<(String, String)>)>;

fn menus(party: &mut Party) -> Menus {
    party.cx.update(|window, cx| {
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
        let menus = menus.map(|menu| {
            let items = menu.items.into_iter().filter_map(shown).collect();
            (menu.name.to_string(), items)
        });
        menus.collect()
    })
}

/// The names of the four menus and of their items, from the first to the last.
fn expected([app, view, window, help]: [&str; 4], names: [&str; 12]) -> Menus {
    let keys = [
        "",
        "cmd-,",
        "cmd-h",
        "alt-cmd-h",
        "",
        "cmd-q",
        "ctrl-cmd-f",
        "cmd-m",
        "cmd-w",
        "",
        "cmd-r",
        "",
    ];
    let items = names.iter().zip(keys);
    let items: Vec<_> = items
        .map(|(name, key)| ((*name).to_owned(), key.to_owned()))
        .collect();
    vec![
        (app.to_owned(), items[..6].to_vec()),
        (view.to_owned(), items[6..7].to_vec()),
        (window.to_owned(), items[7..9].to_vec()),
        (help.to_owned(), items[9..].to_vec()),
    ]
}

#[test]
fn the_menus_have_their_items_and_keys_in_both_languages() {
    let mut party = Party::new(two_songs());
    let thai = expected(
        ["Qaraoke", "มุมมอง", "หน้าต่าง", "วิธีใช้"],
        [
            "เกี่ยวกับ Qaraoke",
            "ตั้งค่า…",
            "ซ่อน Qaraoke",
            "ซ่อนแอปอื่น",
            "แสดงทั้งหมด",
            "ออกจาก Qaraoke",
            "เต็มจอ",
            "ย่อ",
            "ปิด",
            "ปัญหาที่รู้แล้ว",
            "แจ้งปัญหา…",
            "ขอความช่วยเหลือ",
        ],
    );
    assert_eq!(menus(&mut party), thai);
    party.select_setting("ไทย");
    party.press("right");
    let english = expected(
        ["Qaraoke", "View", "Window", "Help"],
        [
            "About Qaraoke",
            "Settings…",
            "Hide Qaraoke",
            "Hide Others",
            "Show All",
            "Quit Qaraoke",
            "Full Screen",
            "Minimize",
            "Close",
            "Known Problems",
            "Report a Problem…",
            "Get Help",
        ],
    );
    assert_eq!(menus(&mut party), english);
    party.press("left");
    assert_eq!(menus(&mut party), thai);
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
fn the_help_menu_leads_to_the_report_and_the_two_pages() {
    let mut party = Party::new(two_songs());
    party.choose_in_menu("แจ้งปัญหา…");
    assert!(party.report_page().is_some());
    assert_eq!(party.opened_link(), None);
    for (name, page) in [
        ("ปัญหาที่รู้แล้ว", "docs/known-problems.md"),
        ("ขอความช่วยเหลือ", "SUPPORT.md"),
    ] {
        party.choose_in_menu(name);
        let link = format!("https://github.com/fourbite/qaraoke/blob/main/{page}");
        assert_eq!(party.opened_link(), Some(link));
    }
}

#[test]
fn the_key_for_the_settings_acts_once_however_long_it_is_held_down() {
    let mut party = Party::new(two_songs());
    party.hold_down("cmd-,");
    assert!(party.settings().is_some());
    party.hold_down("cmd-,");
    assert!(party.settings().is_none());
}
