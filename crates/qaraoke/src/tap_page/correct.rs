//! The step in which somebody listens to the words, and moves a piece or changes a line.

use std::time::Duration;

use gpui::{App, AppContext, Context, Entity};

use super::{MOST_WORDS, Step, TapPage};
use crate::{
    player::Player,
    search_box::SearchBox,
    words::{self, Text},
};

/// How much is heard before a piece that was moved.
const BEFORE_PIECE: Duration = Duration::from_secs(1);

impl TapPage {
    /// The piece that is sung at this moment, while the music plays.
    pub(super) fn heard(&self, cx: &mut Context<Self>) -> Option<(usize, usize)> {
        if !self.is_playing(cx) {
            return None;
        }
        let place = self.player.update(cx, |player, _| player.lyric_place());
        self.work.piece_at(place.position)
    }

    /// Lets the music wait. When it went on to another line, that is the selected one now.
    fn stay(&mut self, cx: &mut Context<Self>) {
        let heard = self.heard(cx);
        self.pause(cx);
        if let Some(heard) = heard.filter(|heard| heard.0 > self.piece.0) {
            self.piece = heard;
        }
    }

    /// Starts at the selected line, or lets the music wait.
    pub(super) fn listen(&mut self, cx: &mut Context<Self>) {
        if self.is_playing(cx) {
            self.stay(cx);
        } else {
            self.play_from(self.work.start_of((self.piece.0, 0)), cx);
        }
    }

    pub(super) fn select_line(&mut self, by: isize, cx: &mut Context<Self>) {
        self.stay(cx);
        let last = self.work.words().lines().len().saturating_sub(1);
        self.piece = (self.piece.0.saturating_add_signed(by).min(last), 0);
    }

    pub(super) fn check_hints(&self, cx: &App) -> Vec<(&'static str, Text)> {
        let listen = if self.is_playing(cx) {
            words::PAUSE_MUSIC
        } else {
            words::LISTEN
        };
        vec![
            (words::ENTER_KEY, listen),
            (words::UP_DOWN_KEYS, words::LINE),
            (words::ARROW_KEYS, words::PIECE),
            (words::MOVE_PIECE_KEYS, words::MOVE_PIECE),
            (words::CHANGE_LINE_KEY, words::CHANGE_LINE),
            (words::SING_NOW_KEY, words::TO_SAVE),
        ]
    }

    /// Goes to the next piece or the one before, also in another line.
    pub(super) fn select_piece(&mut self, by: isize, cx: &mut Context<Self>) {
        self.stay(cx);
        let (line, piece) = self.piece;
        let pieces = |line| self.work.times(line).len();
        self.piece = if by.is_negative() {
            match (line, piece) {
                (0, 0) => (0, 0),
                (line, 0) => (line - 1, pieces(line - 1) - 1),
                _ => (line, piece - 1),
            }
        } else if piece + 1 < pieces(line) {
            (line, piece + 1)
        } else if line + 1 < self.work.words().lines().len() {
            (line + 1, 0)
        } else {
            (line, piece)
        };
    }

    /// Moves the selected piece, later when positive, and plays it again.
    pub fn move_piece(&mut self, steps: i32, cx: &mut Context<Self>) {
        if self.step != Step::Check {
            return;
        }
        self.stay(cx);
        let has_changed = self.work.move_piece(self.piece, steps);
        self.changed(has_changed, cx);
        let (line, piece) = self.piece;
        // untested: this step is only there while every piece has its time
        let Some(tap) = self.work.times(line)[piece] else {
            return;
        };
        self.play_from(tap.start.saturating_sub(BEFORE_PIECE), cx);
    }

    /// Opens a field with the words of the selected line.
    pub fn change_line(&mut self, cx: &mut Context<Self>) {
        let line = match self.step {
            Step::Words => self.line.place(),
            Step::Check => {
                self.stay(cx);
                self.piece.0
            }
            _ => return,
        };
        self.said_last = None;
        if let Some(line) = self.work.words().lines().get(line) {
            let search = self.search.read(cx);
            let field = search.with_text(words::LINE_WORDS, line.text(), MOST_WORDS);
            self.line_field = Some(cx.new(|_| field));
        }
        cx.notify();
    }

    /// Takes what is in the field. An empty one changes nothing.
    pub(super) fn use_line(&mut self, field: &Entity<SearchBox>, cx: &mut Context<Self>) {
        self.line_field = None;
        let is_checked = self.step == Step::Check;
        let line = if is_checked {
            self.piece.0
        } else {
            self.line.place()
        };
        let has_changed = self.work.change_line(line, field.read(cx).text());
        if has_changed {
            self.lyric_size = None;
            self.place = 0;
            self.piece.1 = 0;
            self.tap_what_is_open(cx);
            if is_checked && self.step == Step::Taps {
                self.said_last = Some((words::NEW_WORDS.into(), false));
            }
        }
        self.changed(has_changed, cx);
    }

    /// Without a time for each piece there is nothing to correct yet.
    pub(super) fn tap_what_is_open(&mut self, cx: &mut Context<Self>) {
        if self.step == Step::Check && !self.work.is_done() {
            self.player.update(cx, Player::end_try_out);
            self.step = Step::Taps;
        }
    }
}
