//! The field for the name of a singer, in the row of a song in the queue, with the names below it.

use gpui::{App, Context, Entity, EventEmitter, Pixels, Subscription, div, prelude::*, relative};

use super::{List, Picker, Row, number};
use crate::{
    picker::rows::{Look, row, wide},
    search_box::{Edited, SearchBox},
    theme,
    words::{self, Text},
};

/// More would hide the queue.
const MOST_NAMES: usize = 5;

pub struct Naming {
    /// The one in the queue that gets the name.
    entry: u64,
    field: Entity<SearchBox>,
    /// The names below the field.
    names: Vec<String>,
    /// The name that Enter takes. Without one, it takes what is in the field.
    selected: Option<usize>,
    /// The same key again deletes the selected name.
    asks_to_delete: bool,
    _edits: Subscription,
}

/// The field came or went, so other keys work now.
pub struct NameFieldChanged;

impl EventEmitter<NameFieldChanged> for Picker {}

/// What a row of the queue is.
pub enum QueueRow {
    /// The song at this place.
    Entry(usize),
    /// One of the names below the field.
    Name(usize),
}

impl Naming {
    /// The keys that do something now.
    pub fn hints(&self) -> Vec<(&'static str, Text)> {
        let mut hints = vec![(words::ENTER_KEY, words::USE_NAME)];
        if !self.names.is_empty() {
            hints.push((words::UP_DOWN_KEYS, words::PICK_NAME));
        }
        if self.selected.is_some() {
            hints.push((words::REMOVE_KEY, words::DELETE_NAME));
        }
        hints.push((words::ESCAPE_KEY, words::LEAVE_NAME));
        hints
    }

    fn select(&mut self, name: Option<usize>) {
        self.selected = name;
        self.asks_to_delete = false;
    }

    fn selected_name(&self) -> Option<&String> {
        self.names.get(self.selected?)
    }
}

impl Picker {
    /// Opens the field for the selected song of the queue. Gives whether there is one.
    pub fn name_singer(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(entry) = self.queued.filter(|_| self.list == List::Queue) else {
            return false;
        };
        let mut waiting = self.host.read(cx).waiting().iter();
        let entry_waiting = waiting.find(|one| one.id == entry);
        let singer = entry_waiting.and_then(|entry| entry.singer.clone());
        let search = self.search.read(cx);
        let field = search.another(words::WHO_SINGS, &singer.unwrap_or_default());
        let field = cx.new(|_| field);
        self.search.update(cx, |search, cx| search.rest(true, cx));
        self.naming = Some(Naming {
            entry,
            _edits: cx.subscribe(&field, |this, _, _: &Edited, cx| this.find_names(cx)),
            field,
            names: Vec::new(),
            selected: None,
            asks_to_delete: false,
        });
        self.find_names(cx);
        cx.emit(NameFieldChanged);
        true
    }

    /// The field that takes what is typed, while there is one.
    pub fn name_field(&self) -> Option<&Entity<SearchBox>> {
        self.naming.as_ref().map(|naming| &naming.field)
    }

    fn find_names(&mut self, cx: &mut Context<Self>) {
        let Some(naming) = &mut self.naming else {
            return;
        };
        let field = naming.field.read(cx);
        // The name that the song has already does not hide the others.
        let text = if field.is_searching() {
            field.text()
        } else {
            ""
        };
        let names = self.host.read(cx).singers(text).into_iter();
        naming.names = names.take(MOST_NAMES).map(str::to_owned).collect();
        naming.select(None);
        self.show_names(cx);
        cx.notify();
    }

    /// Brings the field and all of its names into sight.
    fn show_names(&self, cx: &App) {
        if let Some(place) = self.naming_place(cx) {
            self.in_queue.show(place + self.names_shown(cx));
        }
    }

    /// After the queue changed. The field goes with its song.
    pub(super) fn follow_naming(&mut self, cx: &mut Context<Self>) {
        if self.naming_place(cx).is_none() {
            self.end_naming(cx);
        }
        self.show_names(cx);
    }

    pub fn end_naming(&mut self, cx: &mut Context<Self>) {
        if self.naming.take().is_some() {
            self.search.update(cx, |search, cx| search.rest(false, cx));
            cx.emit(NameFieldChanged);
            cx.notify();
        }
    }

    /// Goes through the names, down when positive. Above the first one is the field.
    pub fn move_in_names(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(naming) = &mut self.naming {
            let place = naming.selected.map_or(0, |name| name + 1);
            let place = place.saturating_add_signed(by).min(naming.names.len());
            naming.select(place.checked_sub(1));
            cx.notify();
        }
    }

    /// Gives the song the selected name, or the one that was typed.
    pub fn use_name(&mut self, cx: &mut Context<Self>) {
        let Some(naming) = &self.naming else {
            return;
        };
        let typed = || naming.field.read(cx).text().to_owned();
        let name = naming.selected_name().cloned().unwrap_or_else(typed);
        let entry = naming.entry;
        self.end_naming(cx);
        self.host
            .update(cx, |host, cx| host.name_singer(entry, &name, cx));
    }

    /// Asks, and deletes the selected name everywhere when it is called again.
    pub(super) fn delete_name(&mut self, cx: &mut Context<Self>) {
        let Some(naming) = &mut self.naming else {
            return;
        };
        let Some(name) = naming.selected_name().cloned() else {
            return;
        };
        cx.notify();
        if !std::mem::replace(&mut naming.asks_to_delete, true) {
            return;
        }
        let field = naming.field.clone();
        self.host
            .update(cx, |host, cx| host.forget_singer(&name, cx));
        // Enter would bring it back.
        if field.read(cx).text() == name {
            field.update(cx, SearchBox::clear);
        }
        self.find_names(cx);
    }

    /// The place in the queue of the song that gets a name.
    fn naming_place(&self, cx: &App) -> Option<usize> {
        let entry = self.naming.as_ref()?.entry;
        let mut waiting = self.host.read(cx).waiting().iter();
        waiting.position(|one| one.id == entry)
    }

    pub(super) fn is_naming(&self, place: usize, cx: &App) -> bool {
        self.naming_place(cx) == Some(place)
    }

    /// How many rows the names take.
    pub(super) fn names_shown(&self, cx: &App) -> usize {
        let naming = self
            .naming
            .as_ref()
            .filter(|_| self.naming_place(cx).is_some());
        naming.map_or(0, |naming| naming.names.len())
    }

    pub(super) fn queue_row_at(&self, row: usize, cx: &App) -> QueueRow {
        let names = self.names_shown(cx);
        let below_field = self
            .naming_place(cx)
            .and_then(|place| row.checked_sub(place + 1));
        match below_field {
            None => QueueRow::Entry(row),
            Some(name) if name < names => QueueRow::Name(name),
            Some(_) => QueueRow::Entry(row - names),
        }
    }

    pub(super) fn naming_row(
        &self,
        row_place: usize,
        place: usize,
        text_size: Pixels,
        cx: &Context<Self>,
    ) -> Row {
        let look = Look::Marked;
        let host = self.host.read(cx);
        let title = host.title(&host.waiting()[place].path);
        let field = self.naming.as_ref().map(|naming| naming.field.clone());
        // A click here is about the text and not about the song.
        row(row_place, look, text_size, cx, |_, _, _| {}, |_, _| {})
            .child(number(place, look, cx))
            .child(div().flex_none().w(relative(0.5)).children(field))
            .child(wide(title, theme::muted(cx)))
    }

    pub(super) fn name_row(
        &self,
        row_place: usize,
        name: usize,
        text_size: Pixels,
        cx: &Context<Self>,
    ) -> Row {
        let click = move |this: &mut Self, _, cx: &mut Context<Self>| {
            if let Some(naming) = &mut this.naming {
                naming.select(Some(name));
                cx.notify();
            }
        };
        let naming = self.naming.as_ref();
        let is_selected = naming.is_some_and(|naming| naming.selected == Some(name));
        let is_asked = naming.is_some_and(|naming| is_selected && naming.asks_to_delete);
        let text = naming.and_then(|naming| naming.names.get(name));
        let text = text.cloned().unwrap_or_default();
        let text = if is_asked {
            words::delete_name(&text).get(cx)
        } else {
            text
        };
        let look = Look::new(is_selected, true);
        row(row_place, look, text_size, cx, click, Self::use_name)
            // Under the field, and not under the number of the song.
            .pl(text_size * 2.5)
            .child(wide(text, look.color(theme::text(cx), cx)))
    }
}

/// What the tests of the window look at.
#[cfg(test)]
impl Picker {
    /// What is in the field, the names below it, and the one that is selected.
    pub fn naming(&self, cx: &App) -> Option<(String, Vec<String>, Option<String>)> {
        let naming = self.naming.as_ref()?;
        let text = naming.field.read(cx).text().to_owned();
        let selected = naming.selected_name().cloned();
        Some((text, naming.names.clone(), selected))
    }

    pub fn asks_to_delete(&self) -> bool {
        let naming = self.naming.as_ref();
        naming.is_some_and(|naming| naming.asks_to_delete)
    }
}
