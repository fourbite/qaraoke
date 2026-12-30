//! A speaker that goes away and comes back, and the settings of the sound.

use super::{new_year::beat, *};

/// How much higher a note is in the next key.
const SEMITONE: f32 = 1.059_463;

/// How many speakers were opened and not let go yet.
pub(super) fn open_speakers(room: &Mutex<Room>) -> usize {
    let room = room.lock().unwrap();
    room.opened - room.closed
}

impl Party {
    pub(super) fn unplug(&mut self) {
        let mut room = self.room.lock().unwrap();
        (room.is_lost, room.is_unplugged) = (true, true);
    }

    pub(super) fn plug_in(&mut self) {
        self.room.lock().unwrap().is_unplugged = false;
    }

    pub(super) fn speakers_opened(&self) -> usize {
        self.room.lock().unwrap().opened
    }

    /// Lets the speaker go for a while, in which the app tries to open another one.
    pub(super) fn lose_speaker(&mut self) {
        self.unplug();
        self.play(ms(3000));
    }

    pub(super) fn wait_for_speaker(&mut self, before: usize) {
        self.wait_until(|party| party.speakers_opened() > before);
    }

    /// What the stage says about the speaker.
    pub(super) fn stage_trouble(&mut self) -> Option<String> {
        let window = self.window.clone();
        self.cx.read(|cx| {
            let stage = window.read(cx).stage.as_ref()?;
            stage.read(cx).trouble(cx)
        })
    }

    pub(super) fn settings(&mut self) -> Option<Entity<SettingsPage>> {
        let window = self.window.clone();
        self.cx.read(|cx| window.read(cx).settings.clone())
    }

    /// Every row of the settings, with a star before the ones in use.
    pub(super) fn rows(&mut self) -> Vec<String> {
        let page = self.settings().expect("the settings are open");
        self.cx.read(|cx| page.read(cx).rows(cx))
    }

    pub(super) fn selected_setting(&mut self) -> Option<String> {
        let page = self.settings()?;
        self.cx.read(|cx| page.read(cx).selected_row(cx))
    }

    fn settings_trouble(&mut self) -> Option<String> {
        let page = self.settings()?;
        self.cx.read(|cx| page.read(cx).trouble_text(cx))
    }

    /// Goes to the row with this text, and opens the settings for it.
    pub(super) fn select_setting(&mut self, text: &str) {
        if self.settings().is_none() {
            self.press(&command(","));
        }
        let is_there = |party: &mut Self| party.rows().iter().position(|row| row == text);
        self.wait_until(|party| is_there(party).is_some());
        let place = is_there(self).unwrap();
        (0..40).for_each(|_| self.press("up"));
        (0..place).for_each(|_| self.press("down"));
        assert_eq!(self.selected_setting().as_deref(), Some(text));
    }

    /// The same without the folders, which are above the speakers.
    pub(super) fn rows_from_speaker(&mut self) -> Vec<String> {
        let mut rows = self.rows();
        let is_speaker = |row: &String| {
            let row = row.trim_start_matches("* ");
            row.starts_with("ตามระบบ") || row.starts_with("Same as the system")
        };
        let first = rows.iter().position(is_speaker);
        rows.split_off(first.expect("the speakers are there"))
    }

    fn devices(&mut self, names: &[&'static str]) {
        self.room.lock().unwrap().devices = names.to_vec();
    }

    pub(super) fn choose_file(&mut self, file: PathBuf) {
        self.cx.platform().simulate_path_prompt_response(|options| {
            assert!(options.files && !options.directories && !options.multiple);
            Some(vec![file])
        });
    }

    fn lyric_position(&mut self) -> Duration {
        let player = self.player();
        self.cx
            .update(|_, cx| player.update(cx, |player, _| player.lyric_place().position))
    }

    fn is_testing(&mut self) -> bool {
        let player = self.player();
        self.cx.read(|cx| player.read(cx).is_testing())
    }
}

/// Two speakers, of which the system uses the first.
fn two_speakers() -> Arc<Mutex<Room>> {
    Arc::new(Mutex::new(Room {
        devices: vec!["Laptop", "TV"],
        ..Room::default()
    }))
}

fn party_in(folder: Folder, room: Arc<Mutex<Room>>) -> Party {
    let sound_font = folder.sound_font();
    let mut party = Party::start(folder, Some(sound_font), room);
    party.add_folder();
    party
}

#[test]
fn a_song_goes_on_where_it_was_when_there_is_a_speaker_again() {
    let mut party = Party::new(band());
    party.sing("Band");
    party.press("up tab");
    party.play(ms(990));
    let position = party.position();
    party.lose_speaker();
    assert!(party.is_on_stage());
    assert_eq!(party.song_on().as_deref(), Some("Band"));
    assert_eq!(party.position(), position);
    let text = words::trouble(Trouble::OutputLost).thai;
    assert_eq!(party.stage_trouble().as_ref(), Some(&text));
    // Nobody hears it, and it may be a long night.
    assert_eq!(party.display_holds(), 0);
    // The picker says it as well, before anything else.
    party.press("escape");
    assert_eq!(party.foot().said.as_ref(), Some(&text));
    party.press("escape");

    let before = party.speakers_opened();
    party.plug_in();
    party.wait_for_speaker(before);
    assert_eq!(party.position(), position);
    assert_eq!(party.stage_trouble(), None);
    // One line for the loss, however often the app looked for another one.
    let lost = Event::Trouble(Trouble::OutputLost);
    let opened = Event::SpeakerOpened(Some(2048));
    assert_eq!(party.logged(), [opened, lost, opened]);
    assert_eq!(party.value(), Some(words::plays_on("Laptop").thai));
    assert_eq!(party.display_holds(), 1);
    party.play(ms(500));
    assert_eq!(party.position(), position + ms(500));
    // In its key, and without the guide melody.
    let settings = party.song_settings().unwrap();
    assert_eq!((settings.key, settings.has_guide_melody), (1, false));
    let notes = [BETWEEN, MELODY].map(|note| note * SEMITONE);
    assert_eq!(hears_notes(&mut party, notes), [true, false]);
}

#[test]
fn a_song_that_was_paused_stays_paused_with_the_next_speaker() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.play(ms(1000));
    party.lose_speaker();
    party.press("space");
    let (position, before) = (party.position(), party.speakers_opened());
    party.plug_in();
    party.wait_for_speaker(before);
    party.play(ms(1000));
    assert_eq!(party.position(), position);
    party.press("space");
    party.play(ms(500));
    assert_eq!(party.position(), position + ms(500));
}

#[test]
fn a_speaker_that_is_lost_during_a_pause_is_noticed_at_once() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.play(ms(1000));
    party.press("space");
    let position = party.position();
    party.lose_speaker();
    assert_eq!(
        party.stage_trouble(),
        Some(words::trouble(Trouble::OutputLost).thai)
    );
    // What is pressed in the meantime counts: from the place that was chosen, and in another key.
    party.press("right up space");
    let before = party.speakers_opened();
    party.plug_in();
    party.wait_for_speaker(before);
    party.play(ms(500));
    assert_eq!(party.position(), position + ms(5500));
}

#[test]
fn a_song_can_be_chosen_or_ended_while_there_is_no_speaker() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.lose_speaker();
    party.press("escape");
    party.cx.simulate_input("Sun");
    party.press(&command("enter"));
    party.play(ms(1000));
    assert_eq!(party.song_on().as_deref(), Some("Moon"));
    let before = party.speakers_opened();
    party.plug_in();
    party.wait_for_speaker(before);
    party.wait_for("Sun");
    assert!(hears(&party));

    party.lose_speaker();
    party.press(&command("right"));
    assert_eq!(party.song_on(), None);
    // Nobody needs a speaker now, so the app does not look for one all night.
    party.play(ms(2000));
    let text = words::trouble(Trouble::NoOutput).thai;
    assert_eq!(party.foot().said.as_ref(), Some(&text));
    let before = party.speakers_opened();
    party.plug_in();
    party.play(ms(3000));
    assert_eq!(party.speakers_opened(), before);
}

#[test]
fn the_window_goes_on_while_a_speaker_goes() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.unplug();
    let (player, room) = (party.player(), party.room.clone());
    party.cx.update(|_, cx| {
        player.update(cx, Player::toggle_pause);
        assert_eq!(player.read(cx).trouble(), Some(Trouble::OutputLost));
        assert_eq!(room.lock().unwrap().closed, 0);
    });
    party.wait_until(|_| room.lock().unwrap().closed == 1);
}

#[test]
fn another_speaker_takes_over_the_song_and_is_used_the_next_time() {
    let mut party = party_in(two_songs(), two_speakers());
    party.sing("Moon");
    party.play(ms(990));
    party.press(&command(","));
    party.wait_until(|party| party.rows_from_speaker().len() == 26);
    let rows = party.rows_from_speaker();
    assert_eq!(rows[..3], ["* ตามระบบ (Laptop)", "Laptop", "TV"]);
    let before = party.speakers_opened();
    party.select_setting("TV");
    party.press("enter");
    party.wait_for_speaker(before);
    assert_eq!(
        party.rows_from_speaker()[..3],
        ["ตามระบบ", "Laptop", "* TV"]
    );
    party.play(ms(500));
    assert_eq!(party.position(), ms(1500));

    // It goes, and the one of the system plays. The choice stays.
    party.devices(&["Laptop"]);
    let before = party.speakers_opened();
    party.room.lock().unwrap().is_lost = true;
    party.wait_for_speaker(before);
    party.wait_until(|party| {
        party.rows_from_speaker()[2] == format!("* {}", words::SPEAKER_AWAY.thai)
    });
    assert_eq!(
        party.rows_from_speaker()[..2],
        ["ตามระบบ (Laptop)", "Laptop"]
    );
    drop_party(party, |folder| {
        let mut party = party_in(folder, two_speakers());
        party.press(&command(","));
        party.wait_until(|party| party.rows_from_speaker()[..3] == ["ตามระบบ", "Laptop", "* TV"]);
        party.select_setting("ตามระบบ");
        party.press("enter");
        party.wait_until(|party| party.rows_from_speaker()[0] == "* ตามระบบ (Laptop)");
    });
}

#[test]
fn the_volume_changes_what_is_heard_and_stays() {
    let mut party = Party::new(beat());
    party.sing("Beat");
    let full = party.loudness();
    party.select_setting("100%");
    party.press("right");
    assert_eq!(party.selected_setting().as_deref(), Some("100%"));
    (0..10).for_each(|_| party.press("left"));
    assert_eq!(party.selected_setting().as_deref(), Some("50%"));
    party.loudness();
    assert!((party.loudness() / full - 0.25).abs() < 0.02);
    // Another speaker is not louder for a moment.
    (0..20).for_each(|_| party.press("left"));
    assert_eq!(party.selected_setting().as_deref(), Some("0%"));
    party.unplug();
    party.play(ms(1000));
    let before = party.speakers_opened();
    party.plug_in();
    party.wait_for_speaker(before);
    assert_eq!(party.loudness(), 0.);
    party.press("right right");

    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        party.select_setting("10%");
    });
}

#[test]
fn each_speaker_has_its_own_lyric_timing() {
    let mut party = party_in(two_songs(), two_speakers());
    party.sing("Moon");
    party.play(ms(1990));
    party.select_setting("ตามเสียง");
    party.press("right right right");
    assert_eq!(party.selected_setting().as_deref(), Some("ช้าลง 0.15 วินาที"));
    assert_eq!(party.position(), ms(2000));
    assert_eq!(party.lyric_position(), ms(1850));
    (0..30).for_each(|_| party.press("left"));
    assert_eq!(party.selected_setting().as_deref(), Some("เร็วขึ้น 1.00 วินาที"));
    assert_eq!(party.lyric_position(), ms(3000));
    (0..50).for_each(|_| party.press("right"));
    assert_eq!(party.selected_setting().as_deref(), Some("ช้าลง 1.00 วินาที"));

    // The system goes to the other one by itself.
    party.devices(&["TV", "Laptop"]);
    let before = party.speakers_opened();
    party.room.lock().unwrap().is_lost = true;
    party.wait_for_speaker(before);
    assert_eq!(party.lyric_position(), party.position());
    party.select_setting("ตามเสียง");
    party.press("right");
    drop_party(party, |folder| {
        for (first, text) in [("Laptop", "ช้าลง 1.00 วินาที"), ("TV", "ช้าลง 0.05 วินาที")]
        {
            let room = Arc::new(Mutex::new(Room {
                devices: vec![first],
                ..Room::default()
            }));
            let font = folder.sound_font();
            let copy = Folder::new();
            fs::create_dir_all(copy.0.join("data")).unwrap();
            for file in fs::read_dir(folder.0.join("data")).unwrap() {
                let file = file.unwrap();
                fs::copy(file.path(), copy.0.join("data").join(file.file_name())).unwrap();
            }
            let mut party = Party::start(copy, Some(font), room);
            party.select_setting(text);
        }
    });
}

#[test]
fn the_test_plays_beats_and_then_gives_the_song_back() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.play(ms(1990));
    party.press("space");
    party.play(ms(500));
    party.select_setting("ตามเสียง");
    party.press("enter");
    assert!(party.is_testing());
    // Silent for a second, then the drum.
    assert_eq!(party.loudness(), 0.);
    party.play(ms(400));
    assert!(party.loudness() > 0.01);
    party.press("right");
    assert_eq!(party.selected_setting().as_deref(), Some("ช้าลง 0.05 วินาที"));
    assert_eq!(party.position(), ms(2000));
    party.press("enter");
    assert!(!party.is_testing());
    party.play(ms(500));
    assert_eq!(party.position(), ms(2000));

    // Leaving the page ends it too, and a song that played plays on.
    party.press("escape space");
    party.select_setting("ช้าลง 0.05 วินาที");
    party.press("enter");
    party.play(ms(2000));
    party.press("escape");
    assert!(!party.is_testing());
    party.play(ms(500));
    assert_eq!(party.position(), ms(2500));
}

#[test]
fn a_test_without_a_song_ends_in_silence_and_survives_another_speaker() {
    let mut party = Party::new(two_songs());
    party.wait_for_speaker(0);
    party.select_setting("ตามเสียง");
    party.press("enter");
    party.play(ms(900));
    assert!(party.loudness() > 0.01);
    party.lose_speaker();
    assert_eq!(
        party.settings_trouble(),
        Some(words::trouble(Trouble::OutputLost).thai)
    );
    let before = party.speakers_opened();
    party.plug_in();
    party.wait_for_speaker(before);
    assert_eq!(party.settings_trouble(), None);
    party.play(ms(900));
    assert!(party.loudness() > 0.01);
    party.press("enter");
    party.play(ms(500));
    assert_eq!(party.loudness(), 0.);
}

#[test]
fn the_countdown_ends_the_test_and_is_silent() {
    let mut party = Party::new(beat());
    party.set_time(new_year::eve("23:59:45"));
    party.sing("Beat");
    party.select_setting("ตามเสียง");
    party.press("enter");
    party.set_time(new_year::eve("23:59:50"));
    assert!(!party.is_testing());
    assert_eq!(party.loudness(), 0.);
    assert_eq!(party.loudness(), 0.);
    // Nobody sees the page now.
    party.press("enter");
    assert!(!party.is_testing());
}

#[test]
fn a_bad_sound_font_leaves_the_one_that_works() {
    let folder = beat();
    let bad = folder.songs().join("Beat.kar");
    let good = folder.0.join("other.sf2");
    fs::write(&good, sound_font_bytes()).unwrap();
    let mut party = Party::new(folder);
    party.sing("Beat");
    party.select_setting("sounds.sf2");
    party.press("enter");
    party.choose_file(bad);
    let text = words::SOUND_FONT_REFUSED.thai;
    party.wait_until(|party| party.settings_trouble().as_deref() == Some(text));
    assert_eq!(party.selected_setting().as_deref(), Some("sounds.sf2"));
    let before = party.position();
    party.play(ms(500));
    assert_eq!(party.position(), before + ms(500));
    assert!(party.loudness() > 0.01);

    party.press("enter");
    party.choose_file(good);
    party.wait_until(|party| party.selected_setting().as_deref() == Some("other.sf2"));
    assert_eq!(party.settings_trouble(), None);
    party.play(ms(500));
    assert!(party.position() > before + ms(1000));
    assert!(party.loudness() > 0.01);
    drop_party(party, |folder| {
        let mut party = Party::start(folder, None, Arc::default());
        party.select_setting("other.sf2");
    });
}

#[test]
fn a_bad_sound_font_during_a_loss_does_not_strand_the_song() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.lose_speaker();
    party.select_setting("sounds.sf2");
    party.press("enter");
    let bad = party.folder.songs().join("Moon.kar");
    party.choose_file(bad);
    party.play(ms(1000));
    let before = party.speakers_opened();
    party.plug_in();
    party.wait_for_speaker(before);
    let position = party.position();
    party.play(ms(500));
    assert_eq!(party.position(), position + ms(500));
}

#[test]
fn the_settings_open_everywhere_and_go_back_to_the_same_screen() {
    let mut party = Party::new(two_songs());
    let toggle = command(",");
    party.press(&toggle);
    assert!(party.settings().is_some());
    party.press(&toggle);
    assert!(party.settings().is_none());
    party.sing("Moon");
    party.press(&command("i"));
    party.press(&toggle);
    party.press("escape");
    assert!(party.settings().is_none() && party.choices().is_some());
    party.press("escape");
    assert!(party.is_on_stage());
    // A letter starts a search, as on the other screens.
    party.press(&toggle);
    party.cx.simulate_input("s");
    assert!(party.settings().is_none() && !party.is_on_stage());
    assert_eq!(party.searched(), "s");

    // The queue is not in sight, so its key does nothing.
    party.press("escape");
    party.add_to_queue(&["Sun"]);
    party.press("tab");
    party.press(&toggle);
    party.press(&command("backspace"));
    assert_eq!(party.queue(), ["Sun"]);
}

#[test]
fn the_light_of_the_test_is_small_and_goes_on_with_the_beat() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.use_sound_font();
    party.wait_for_speaker(0);
    party.select_setting("ตามเสียง");
    let head = Bounds::new(gpui::point(px(0.), px(0.)), size(px(960.), px(66.)));
    party.press("enter");
    party.play(ms(500));
    assert_eq!(picture(&mut party, &mut screen).count(head, ACCENT), 0);
    party.play(ms(550));
    let lit = picture(&mut party, &mut screen);
    let light = lit.count(head, ACCENT);
    let all = (960. * 600. * lit.scale * lit.scale) as usize;
    assert!(light > 100 && light < all / 500, "{light} of {all}");
    party.play(ms(200));
    assert_eq!(picture(&mut party, &mut screen).count(head, ACCENT), 0);
}

#[test]
fn a_speaker_that_goes_while_nobody_sings_is_not_the_one_in_the_settings() {
    let mut party = party_in(two_songs(), two_speakers());
    party.wait_for_speaker(0);
    party.play(ms(1000));
    party.press(&command(","));
    let before = party.speakers_opened();
    party.devices(&["TV"]);
    party.room.lock().unwrap().is_lost = true;
    party.wait_for_speaker(before);
    assert_eq!(party.rows_from_speaker()[0], "* ตามระบบ (TV)");
}

#[test]
fn a_song_that_is_chosen_during_the_test_waits_and_the_beats_go_on() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.add_to_queue(&["Sun"]);
    party.select_setting("ตามเสียง");
    party.press("enter");
    party.lose_speaker();
    party.press(&command("right"));
    party.play(ms(500));
    let before = party.speakers_opened();
    party.plug_in();
    party.wait_for_speaker(before);
    assert_eq!(party.song_on().as_deref(), Some("Sun"));
    assert!(party.is_testing());
    party.play(ms(900));
    assert!(party.loudness() > 0.01);
    assert_eq!(party.position(), ms(0));
    party.press("enter");
    party.play(ms(500));
    assert_eq!(party.position(), ms(500));
}

#[test]
fn a_lost_speaker_is_told_before_a_bad_sound_font() {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.select_setting("sounds.sf2");
    party.press("enter");
    let bad = party.folder.songs().join("Moon.kar");
    party.choose_file(bad);
    party.wait_until(|party| party.settings_trouble().is_some());
    party.lose_speaker();
    let text = words::trouble(Trouble::OutputLost).thai;
    assert_eq!(party.settings_trouble(), Some(text));
}

#[test]
fn choosing_the_speaker_that_plays_changes_nothing_and_one_that_is_back_gets_the_song() {
    let mut party = party_in(two_songs(), two_speakers());
    party.sing("Moon");
    let opened = party.speakers_opened();
    party.select_setting("* ตามระบบ (Laptop)");
    party.press("enter");
    party.play(ms(500));
    assert_eq!(party.speakers_opened(), opened);

    party.select_setting("TV");
    party.press("enter");
    party.wait_for_speaker(opened);
    party.devices(&["Laptop"]);
    party.room.lock().unwrap().is_lost = true;
    party.wait_for_speaker(opened + 1);
    party.devices(&["Laptop", "TV"]);
    party.select_setting("* TV");
    party.press("enter");
    party.wait_for_speaker(opened + 2);
    assert_eq!(party.rows_from_speaker()[0], "ตามระบบ");
}

#[test]
fn there_is_no_test_without_a_speaker_or_while_songs_are_held() {
    let mut party = Party::start(two_songs(), None, Arc::default());
    party.select_setting("ตามเสียง");
    party.press("enter");
    assert!(!party.is_testing());

    party.use_sound_font();
    party.wait_for_speaker(0);
    let player = party.player();
    party.cx.update(|_, cx| {
        player.update(cx, |player, cx| {
            player.hold(true, cx);
            player.toggle_test(cx);
        });
    });
    assert!(!party.is_testing());
}

#[test]
fn the_selected_row_stays_and_is_bright_when_a_device_comes() {
    let (mut party, mut screen) = drawn_party(two_songs());
    party.select_setting("100%");
    let bright = |party: &mut Party, screen: &mut OffScreenApp| {
        let picture = picture(party, screen);
        let rows = ["setting 0", "setting 5", "setting 6"];
        rows.map(|row| {
            let row = party.cx.debug_bounds(row).unwrap();
            picture.count(row, ACCENT) > 1000
        })
    };
    assert_eq!(bright(&mut party, &mut screen), [false, true, false]);
    party.devices(&["Laptop", "TV"]);
    party.wait_until(|party| party.rows_from_speaker().len() == 26);
    assert_eq!(party.selected_setting().as_deref(), Some("100%"));
    assert_eq!(bright(&mut party, &mut screen), [false, false, true]);
}

/// Asks for the speaker once more, and does nothing of what follows from it yet.
fn open_again(party: &mut Party) {
    let player = party.player();
    party
        .cx
        .update(|_, cx| player.update(cx, |player, cx| player.use_speaker(None, cx)));
}

#[test]
fn no_speaker_is_left_open_when_the_app_ends() {
    fn plays(_: &mut Party) {}
    fn is_on_its_way_out(party: &mut Party) {
        open_again(party);
    }
    fn is_open_and_nobody_has_it_yet(party: &mut Party) {
        let before = party.speakers_opened();
        open_again(party);
        while party.speakers_opened() == before {
            assert!(party.cx.tick(), "no speaker opens");
        }
        let player = party.player();
        assert!(party.cx.read(|cx| player.read(cx).speaker().is_none()));
    }
    fn is_not_wanted_any_more(party: &mut Party) {
        is_open_and_nobody_has_it_yet(party);
        open_again(party);
    }
    let moments = [
        plays,
        is_on_its_way_out,
        is_open_and_nobody_has_it_yet,
        is_not_wanted_any_more,
    ];
    for (number, moment) in moments.into_iter().enumerate() {
        for closes_window in [false, true] {
            let mut party = Party::new(two_songs());
            party.sing("Moon");
            party.play(ms(500));
            moment(&mut party);
            let room = party.room.clone();
            assert!(open_speakers(&room) > 0);
            end_app(party, closes_window);
            let left_open = room.lock().unwrap().left_open;
            assert_eq!(left_open, Some(0), "{number}, {closes_window}");
        }
    }
}

/// Ends the app while its speaker hangs.
fn end_with_a_speaker_that_hangs(closes_window: bool) {
    let mut party = Party::new(two_songs());
    party.sing("Moon");
    party.play(ms(500));
    party.press("escape");
    party.add_to_queue(&["Sun"]);
    let room = party.room.clone();
    let hangs = room.lock().unwrap().hangs.clone();
    hangs.store(true, Ordering::Relaxed);
    party.cx.executor().allow_blocking_threads();
    let (folder, waited) = time_the_end(party, closes_window);
    hangs.store(false, Ordering::Relaxed);
    assert_eq!(room.lock().unwrap().left_open, Some(1));
    assert!(waited >= ms(9000), "nobody waited for it: {waited:?}");
    assert!(waited < ms(15_000), "it waited for too long: {waited:?}");
    // The library was saved before that.
    let queue = Party::new(folder).queue();
    assert_eq!(queue.last().map(String::as_str), Some("Sun"));
}

#[test]
fn a_speaker_that_hangs_does_not_keep_the_app_open() {
    end_with_a_speaker_that_hangs(false);
}

#[test]
fn a_speaker_that_hangs_does_not_keep_the_app_open_without_its_window() {
    end_with_a_speaker_that_hangs(true);
}
