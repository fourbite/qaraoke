//! The last step: the title, the artist and the folder of the new song.

use std::path::PathBuf;

use gpui::{
    AnyElement, App, Context, Div, Entity, MouseButton, MouseDownEvent, Pixels, div, prelude::*,
    relative,
};
use qaraoke_song::{Problem, SongError};

use super::{Step, TapPage};
use crate::{
    host::OwnSong,
    player::Trouble,
    search_box::SearchBox,
    theme,
    words::{self, Text},
};

/// As much as a `.kar` file is read with, in bytes: 200 letters, and Thai ones have three.
const LONGEST_NAME: usize = 600;

const ROWS: [Text; 3] = [words::TITLE, words::ARTIST, words::FOLDER];
const FOLDER_ROW: usize = 2;

pub(super) struct Form {
    /// The title and the artist.
    names: [Entity<SearchBox>; 2],
    folders: Vec<PathBuf>,
    folder: usize,
    row: usize,
    state: State,
}

enum State {
    Open,
    Saving,
    Saved(PathBuf),
}

impl TapPage {
    pub(super) fn open_form(&mut self, cx: &mut Context<Self>) {
        // untested: the step before is only there after a file was opened
        let Some(song) = &self.song else { return };
        let (folders, folder) = self.host.read(cx).folders_for(&song.path);
        let search = self.search.read(cx);
        let artist = song.artist.as_deref().unwrap_or_default();
        let names = [(words::TITLE, &song.title[..]), (words::NO_ARTIST, artist)];
        let names = names.map(|(hint, text)| search.with_text(hint, text, LONGEST_NAME));
        let names = names.map(|field| cx.new(|_| field));
        self.form = Some(Form {
            names,
            folders,
            folder,
            row: 0,
            state: State::Open,
        });
        self.step = Step::Save;
        self.select_row(0, cx);
    }

    pub(super) fn select_row(&mut self, by: isize, cx: &mut Context<Self>) {
        // untested: the last step always has its form
        let Some(form) = &mut self.form else { return };
        form.row = form.row.saturating_add_signed(by).min(FOLDER_ROW);
        for (row, name) in form.names.iter().enumerate() {
            name.update(cx, |name, cx| name.rest(row != form.row, cx));
        }
    }

    pub(super) fn select_folder(&mut self, by: isize) {
        if let Some(form) = self.form.as_mut().filter(|form| form.row == FOLDER_ROW) {
            let folder = form.folder.saturating_add_signed(by);
            form.folder = folder.min(form.folders.len() - 1);
        }
    }

    /// The field that has the cursor.
    pub(super) fn name_field(&self) -> Option<&Entity<SearchBox>> {
        let form = self.form.as_ref();
        let form = form.filter(|form| matches!(form.state, State::Open))?;
        form.names.get(form.row)
    }

    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        let form = self.form.as_mut();
        let form = form.filter(|form| matches!(form.state, State::Open));
        let Some(((form, song), lyrics)) = form.zip(self.song.as_ref()).zip(self.work.to_lines())
        else {
            return;
        };
        let [title, artist] = form
            .names
            .each_ref()
            .map(|name| name.read(cx).text().to_owned());
        if title.trim().is_empty() {
            return self.refuse(words::NO_TITLE, cx);
        }
        form.state = State::Saving;
        let new = OwnSong {
            music: song.path.clone(),
            length: song.music.duration(),
            title,
            artist,
            lyrics,
            setting: song.setting.clone(),
            work: self.work.to_saved(),
        };
        let folder = form.folders[form.folder].clone();
        self.host
            .update(cx, |host, cx| host.save_song(new, folder, cx));
    }

    /// The page may have another step by now.
    pub(super) fn saved(&mut self, saved: &Result<PathBuf, SongError>, cx: &mut Context<Self>) {
        let form = self.form.as_mut();
        let Some(form) = form.filter(|form| matches!(form.state, State::Saving)) else {
            return;
        };
        match saved {
            Ok(path) => form.state = State::Saved(path.clone()),
            Err(error) => {
                form.state = State::Open;
                let music = self.song.as_ref().map(|song| &song.path);
                let is_music = music == Some(&error.path);
                let why = if is_music && error.problem != Problem::OtherMusic {
                    words::trouble(Trouble::Song(error.problem.into()))
                } else {
                    not_saved(error.problem)
                };
                self.said_last = Some((why, true));
            }
        }
        cx.notify();
    }

    /// The new file, for somebody who wants to sing it now.
    pub fn saved_song(&self) -> Option<PathBuf> {
        match &self.form.as_ref()?.state {
            State::Saved(path) => Some(path.clone()),
            _ => None,
        }
    }

    pub(super) fn form_hints(&self) -> Vec<(&'static str, Text)> {
        let back = (words::ESCAPE_KEY, words::BACK);
        match &self.form {
            Some(form) if matches!(form.state, State::Open) => {
                let folder = (words::ARROW_KEYS, words::ANOTHER_FOLDER);
                let folder = (form.row == FOLDER_ROW).then_some(folder);
                let first = [
                    (words::ENTER_KEY, words::SAVE_SONG),
                    (words::UP_DOWN_KEYS, words::CHOOSE),
                ];
                first.into_iter().chain(folder).chain([back]).collect()
            }
            Some(form) if matches!(form.state, State::Saved(_)) => {
                vec![(words::ENTER_KEY, words::SING_NOW), back]
            }
            _ => vec![back],
        }
    }

    fn folder_name(&self, form: &Form, cx: &App) -> String {
        let folder = &form.folders[form.folder];
        if self.host.read(cx).is_own_folder(folder) {
            words::OWN_FOLDER.get(cx).to_owned()
        } else {
            folder.display().to_string()
        }
    }

    pub(super) fn render_form(&self, text_size: Pixels, cx: &Context<Self>) -> Option<AnyElement> {
        let form = self.form.as_ref()?;
        if matches!(form.state, State::Saved(_)) {
            return None;
        }
        let folder = self.folder_name(form, cx);
        let row = |row: usize| -> Div {
            let click = cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                let on = this.form.as_ref().map_or(0, |form| form.row);
                this.select_row(row as isize - on as isize, cx);
                cx.notify();
            });
            let is_selected = row == form.row;
            let value = div().flex_1().min_w_0().overflow_hidden();
            let value = value.debug_selector(|| format!("value {row}"));
            let value = match form.names.get(row) {
                Some(name) => value.child(name.clone()),
                None => value.truncate().child(folder.clone()),
            };
            div()
                .debug_selector(|| format!("row {row}"))
                .on_mouse_down(MouseButton::Left, click)
                .flex()
                .gap(text_size)
                .px(text_size)
                .py(text_size / 3.)
                .when(is_selected, |row| row.bg(theme::surface(cx)))
                .child(
                    div()
                        .flex_none()
                        .w(text_size * 5.)
                        .text_color(theme::muted(cx))
                        .child(ROWS[row].get(cx)),
                )
                .child(value)
        };
        let rights = div()
            .debug_selector(|| "rights".to_owned())
            .px(text_size)
            .pt(text_size)
            .child(words::RIGHTS.get(cx));
        let form = div().w(relative(0.9)).children((0..ROWS.len()).map(row));
        Some(form.child(rights).into_any_element())
    }
}

/// Why there is no new file.
fn not_saved(problem: Problem) -> Text<String> {
    match problem {
        Problem::Unreadable(std::io::ErrorKind::AlreadyExists) => words::NAME_TAKEN.into(),
        // The words are there, but other players would take them for comments.
        Problem::NoLyrics => words::ALL_AT_START.into(),
        Problem::OtherMusic => words::OTHER_MUSIC.into(),
        Problem::Unreadable(_) => words::SONG_NOT_SAVED.into(),
        problem => words::trouble(Trouble::Song(problem.into())),
    }
}

/// What the tests of the window look at.
#[cfg(test)]
impl TapPage {
    /// What the last row says.
    pub fn folder(&self, cx: &App) -> Option<String> {
        Some(self.folder_name(self.form.as_ref()?, cx))
    }

    /// The title, the artist and the folder.
    pub fn form(&self, cx: &App) -> Option<(String, String, PathBuf)> {
        let form = self.form.as_ref()?;
        let [title, artist] = form
            .names
            .each_ref()
            .map(|name| name.read(cx).text().to_owned());
        Some((title, artist, form.folders[form.folder].clone()))
    }
}

#[cfg(test)]
mod tests {
    use qaraoke_song::MidiError;

    use super::*;

    #[test]
    fn a_problem_with_the_song_itself_has_the_words_it_always_has() {
        let problem = Problem::Midi(MidiError::TooLong);
        let known = words::trouble(Trouble::Song(problem.into()));
        assert_eq!(not_saved(problem), known);
        assert_ne!(not_saved(Problem::NoLyrics), known);
    }
}
