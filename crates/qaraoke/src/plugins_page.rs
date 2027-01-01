//! The plugins in the settings: the list of them, the question before one is added, and the page of one.

use std::{collections::HashMap, time::Instant};

use gpui::{
    App, Context, Entity, Pixels, Point, Render, ScrollHandle, Stateful, Subscription, Task,
    Window, div, prelude::*, relative,
};
use qaraoke_plugins::{Kind, MOST_IN_ANSWER, Question, Use, answer_of};

use crate::{
    countdown,
    host::{Host, HostEvent},
    picker::rows::{Look, Part, Selection, hint, hints, line_row, narrow, row, wide},
    plugins::{Added, Compared, Offer, Plugins, REST, State},
    search_box::SearchBox,
    settings_page::ask_for_file,
    theme, title_bar,
    words::{self, Text},
};

/// How much smaller a long name gets before it is cut off, and the line below it at first.
const SMALLEST: f32 = 0.45;
const BELOW: f32 = 0.75;
/// The size of what a plugin says about itself.
const OWN: f32 = 0.85;
/// The part of a row for what stands at its end.
const END: f32 = 0.2;

pub struct PluginsPage {
    plugins: Entity<Plugins>,
    host: Entity<Host>,
    /// For the field of an answer.
    search: Entity<SearchBox>,
    list: Selection,
    /// The page of the plugin with this SHA-256.
    open: Option<(String, Selection)>,
    /// The next Enter on the last row of that page takes the plugin away.
    asks: bool,
    /// Where an answer is written, with its plugin and its question.
    field: Option<(Added, Question, Entity<SearchBox>)>,
    /// How far the question is read.
    scroll: ScrollHandle,
    /// Since when Enter rests, while there is a question. It says yes only after [`REST`], so the Enter of the file dialog is no
    /// answer.
    rests_since: Option<Instant>,
    /// Draws the page again when Enter counts.
    rest: Option<Task<()>>,
    /// The plugin that is selected in the list, which goes to another place when others come and go.
    selected: Option<String>,
    /// How many songs each plugin reads.
    songs: HashMap<String, usize>,
    _subscriptions: [Subscription; 3],
}

/// A row on the page of one plugin.
#[derive(Clone, Debug, PartialEq)]
enum Item {
    Switch,
    Question(Question),
    Use(Use),
    Remove,
}

impl Item {
    fn is_on_or_off(&self) -> bool {
        match self {
            Self::Switch | Self::Use(_) => true,
            Self::Question(question) => question.kind == Kind::Switch,
            Self::Remove => false,
        }
    }
}

/// What a row says: its text, what stands at its end, and the line below.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub end: String,
    pub below: String,
}

/// A line as it is drawn, with the sizes in which nothing of it is cut off.
struct Sized {
    line: Line,
    text_size: Pixels,
    below_size: Pixels,
}

impl PluginsPage {
    pub fn new(
        plugins: Entity<Plugins>,
        host: Entity<Host>,
        search: Entity<SearchBox>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.observe(&plugins, |this, _, cx| this.follow(cx)),
            cx.observe(&host, |_, _, cx| cx.notify()),
            cx.subscribe(&host, |this, host, event, cx| {
                if let HostEvent::SongsChanged = event {
                    this.songs = host.read(cx).songs_of_readers();
                    cx.notify();
                }
            }),
        ];
        let mut list = Selection::default();
        list.set_lines_from(0);
        Self {
            songs: host.read(cx).songs_of_readers(),
            plugins,
            host,
            search,
            list,
            open: None,
            asks: false,
            field: None,
            scroll: ScrollHandle::new(),
            rests_since: None,
            rest: None,
            selected: None,
            _subscriptions: subscriptions,
        }
    }

    /// A plugin can go while its page is open, such as for another version of it.
    fn follow(&mut self, cx: &mut Context<Self>) {
        if self.open.is_some() && self.opened(cx).is_none() {
            self.close_plugin();
        }
        if !self.has_offer(cx) {
            self.rests_since = None;
        } else if self.rests_since.is_none() {
            self.start_rest(cx);
            // The question before this one may have been read to its end.
            self.scroll.set_offset(Point::default());
        }
        let added = self.plugins.read(cx).added();
        let is_selected = |one: &Added| self.selected.as_ref() == Some(&one.hash);
        self.list
            .follow(added.iter().position(is_selected), added.len() + 1);
        cx.notify();
    }

    fn start_rest(&mut self, cx: &mut Context<Self>) {
        self.rests_since = Some(cx.background_executor().now());
        self.rest = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
        cx.notify();
    }

    /// Whether Enter was let go since the question is there, so that it counts.
    fn has_rested(&self, cx: &App) -> bool {
        let now = cx.background_executor().now();
        self.rests_since.is_some_and(|since| now - since >= REST)
    }

    fn close_plugin(&mut self) {
        (self.open, self.field, self.asks) = (None, None, false);
    }

    fn has_offer(&self, cx: &App) -> bool {
        self.plugins.read(cx).offer().is_some()
    }

    fn opened(&self, cx: &App) -> Option<Added> {
        let (hash, _) = self.open.as_ref()?;
        let mut added = self.plugins.read(cx).added().iter();
        added.find(|one| one.hash == *hash).cloned()
    }

    fn selected(&self, cx: &App) -> Option<Added> {
        self.plugins
            .read(cx)
            .added()
            .get(self.list.place())
            .cloned()
    }

    /// The one that the keys are about: the one whose page is open, or the selected one.
    fn current(&self, cx: &App) -> Option<Added> {
        self.opened(cx).or_else(|| self.selected(cx))
    }

    /// One with a damaged file can only go, and be turned off before that.
    fn items(&self, added: &Added, cx: &App) -> Vec<Item> {
        let is_on = self.plugins.read(cx).is_on(&added.hash, cx);
        let questions = added.questions().iter().cloned().map(Item::Question);
        let uses = added.uses().iter().cloned().map(Item::Use);
        let can_switch = is_on || !added.is_damaged();
        let first = can_switch.then_some(Item::Switch);
        first
            .into_iter()
            .chain(questions)
            .chain(uses)
            .chain([Item::Remove])
            .collect()
    }

    fn selected_item(&self, cx: &App) -> Option<Item> {
        let (_, selected) = self.open.as_ref()?;
        let items = self.items(&self.opened(cx)?, cx);
        items.into_iter().nth(selected.place())
    }

    /// Moves the selection, or reads on in the question.
    pub fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        if self.has_offer(cx) {
            let mut place = self.scroll.offset();
            let most = self.scroll.max_offset().y;
            // Less than half of what is in sight, so that nobody loses the line.
            let step = self.scroll.bounds().size.height * 0.4_f32.copysign(by as f32);
            place.y = (place.y - step).clamp(-most, gpui::px(0.));
            self.scroll.set_offset(place);
            return cx.notify();
        }
        self.field = None;
        self.asks = false;
        self.plugins.update(cx, |plugins, _| plugins.go_on());
        let length = self.opened(cx).map(|added| self.items(&added, cx).len());
        match (&mut self.open, length) {
            (Some((_, selected)), Some(length)) => selected.move_by(by, length),
            _ => {
                self.list
                    .move_by(by, self.plugins.read(cx).added().len() + 1);
                self.selected = self.selected(cx).map(|added| added.hash);
            }
        }
        cx.notify();
    }

    /// Does what the selected row is for, or adds what was offered.
    pub fn choose(&mut self, cx: &mut Context<Self>) {
        if self.has_offer(cx) {
            return self.accept(cx);
        }
        if self.save_answer(cx) {
            return;
        }
        self.plugins.update(cx, |plugins, _| plugins.go_on());
        match self.opened(cx).zip(self.selected_item(cx)) {
            Some((_, Item::Remove)) => self.remove(cx),
            Some((added, Item::Question(question))) if question.kind == Kind::Text => {
                self.write(added, question, cx);
            }
            Some(_) => self.change(1, false, cx),
            None => match self.selected(cx) {
                Some(added) => {
                    let mut selected = Selection::default();
                    selected.set_lines_from(0);
                    self.open = Some((added.hash, selected));
                }
                None => self.ask_for_plugin(cx),
            },
        }
        cx.notify();
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        let has_rested = self.has_rested(cx);
        self.start_rest(cx);
        if !has_rested {
            return;
        }
        self.open = None;
        let offer = self.plugins.read(cx).offer();
        self.selected = offer.map(|offer| offer.added.hash.clone());
        self.plugins.update(cx, Plugins::accept);
    }

    fn remove(&mut self, cx: &mut Context<Self>) {
        let was_asked = std::mem::replace(&mut self.asks, true);
        if let Some((hash, _)) = self.open.take_if(|_| was_asked) {
            self.close_plugin();
            self.plugins
                .update(cx, |plugins, cx| plugins.remove(&hash, cx));
        }
    }

    fn ask_for_plugin(&mut self, cx: &mut Context<Self>) {
        // Without the page, nobody would see the question.
        let page = cx.weak_entity();
        ask_for_file(cx, move |file, cx| {
            let _ = page.update(cx, |page, cx| {
                page.plugins
                    .update(cx, |plugins, cx| plugins.look_at(file, cx));
            });
        });
    }

    /// Turns the selected plugin on or off, or gives a question or a use another value. While a
    /// key repeats, only numbers and choices go on.
    pub fn change(&mut self, steps: i8, is_repeat: bool, cx: &mut Context<Self>) {
        let is_free = !self.has_offer(cx) && self.field.is_none();
        let Some(added) = self.current(cx).filter(|_| is_free) else {
            return;
        };
        self.asks = false;
        let item = self.selected_item(cx);
        if is_repeat && item.as_ref().is_none_or(Item::is_on_or_off) {
            return;
        }
        self.plugins.update(cx, |plugins, cx| match item {
            Some(Item::Question(question)) => {
                let answer = plugins.answer(&added, &question, cx);
                if let Some(answer) = question.step(&answer, steps) {
                    plugins.set_answer(&added, &question, answer, cx);
                }
            }
            Some(Item::Use(wanted)) => {
                let is_allowed = plugins.allows(&added, &wanted, cx);
                plugins.allow(&added, &wanted, !is_allowed, cx);
            }
            Some(Item::Remove) => {}
            Some(Item::Switch) | None => {
                let is_on = plugins.will_be_on(&added.hash, cx);
                plugins.set_on(&added.hash, !is_on, cx);
            }
        });
        cx.notify();
    }

    fn write(&mut self, added: Added, question: Question, cx: &mut Context<Self>) {
        let answer = self.plugins.read(cx).answer(&added, &question, cx);
        let hint = words::NO_ANSWER;
        // A Thai letter has three bytes.
        let room = MOST_IN_ANSWER * 3;
        let field = self.search.read(cx).with_text(hint, &answer, room);
        let field = cx.new(|_| field);
        self.field = Some((added, question, field));
    }

    /// Keeps what was written. Gives `false` when nobody wrote.
    fn save_answer(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((added, question, field)) = self.field.take() else {
            return false;
        };
        let answer = answer_of(field.read(cx).text());
        self.plugins.update(cx, |plugins, cx| {
            plugins.set_answer(&added, &question, answer, cx);
        });
        cx.notify();
        true
    }

    /// Where somebody writes an answer now.
    pub fn field(&self) -> Option<&Entity<SearchBox>> {
        self.field.as_ref().map(|(.., field)| field)
    }

    /// Goes back by one step: from the field, the question or the page of a plugin. Gives `false` on the list.
    pub fn go_back(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        if self.has_offer(cx) {
            self.plugins.update(cx, |plugins, _| plugins.go_on());
        } else if self.field.is_some() {
            self.field = None;
        } else if self.open.is_some() {
            self.close_plugin();
        } else {
            return false;
        }
        true
    }

    fn songs_of(&self, added: &Added, cx: &App) -> Option<usize> {
        let is_on = self.plugins.read(cx).is_on(&added.hash, cx);
        let read = self.songs.get(&added.hash).copied().unwrap_or_default();
        is_on.then_some(read)
    }

    fn switch_text(&self, added: &Added, cx: &App) -> Text {
        let is_on = self.plugins.read(cx).is_on(&added.hash, cx);
        if is_on && self.host.read(cx).are_plugins_off() {
            words::PAUSED
        } else if added.is_damaged() && !is_on {
            words::NO_STATUS
        } else if let Some(State::Stopped(_)) = self.plugins.read(cx).state(added, cx) {
            words::STOPPED
        } else {
            words::on_or_off(is_on)
        }
    }

    /// What does not show of it and why, or else this.
    fn state_or(&self, added: &Added, usual: Text<String>, cx: &App) -> String {
        let state = self.plugins.read(cx).state(added, cx);
        state
            .map_or(usual, |state| words::state_of_plugin(&state))
            .get(cx)
    }

    fn list_lines(&self, cx: &App) -> Vec<Line> {
        let plugins = self.plugins.read(cx);
        let line = |added: &Added| Line {
            text: added.name().get(cx),
            end: self.switch_text(added, cx).get(cx).to_owned(),
            below: self.state_or(
                added,
                words::about_plugin(added, self.songs_of(added, cx)),
                cx,
            ),
        };
        let below = if plugins.added().is_empty() {
            words::WHAT_FOR
        } else {
            words::DROP_PLUGIN
        };
        let is_busy = plugins.is_busy();
        let end = if is_busy {
            words::OPENING
        } else {
            words::NO_STATUS
        };
        let last = Line {
            text: words::ADD_PLUGIN.get(cx).to_owned(),
            end: end.get(cx).to_owned(),
            below: below.get(cx).to_owned(),
        };
        plugins.added().iter().map(line).chain([last]).collect()
    }

    fn item_line(&self, added: &Added, item: &Item, cx: &App) -> Line {
        let plugins = self.plugins.read(cx);
        let line = |text: String, end: &str, below: String| Line {
            text,
            end: end.to_owned(),
            below,
        };
        match item {
            Item::Switch => {
                let kind = words::kind_of_plugin(added, self.songs_of(added, cx));
                let end = self.switch_text(added, cx).get(cx);
                let below = self.state_or(added, kind, cx);
                line(words::USE_PLUGIN.get(cx).to_owned(), end, below)
            }
            Item::Question(question) => {
                let answer = plugins.answer(added, question, cx);
                let answer = shown_answer(question, &answer).get(cx);
                let end = match question.kind {
                    Kind::Text => words::PRESS_TO_WRITE.get(cx),
                    _ => words::ARROW_KEYS,
                };
                line(words::line(&question.name).get(cx), end, answer)
            }
            Item::Use(wanted) if !plugins.gives(wanted) => {
                let [end, below] = [words::NOT_YET_HERE, words::RUNS_WITHOUT];
                let name = words::use_name(wanted).get(cx);
                line(name, end.get(cx), below.get(cx).to_owned())
            }
            Item::Use(wanted) => {
                let is_allowed = plugins.allows(added, wanted, cx);
                let end = if is_allowed { words::YES } else { words::NO };
                let below = words::below_use(wanted).get(cx);
                line(words::use_name(wanted).get(cx), end.get(cx), below)
            }
            Item::Remove => self.remove_line(added, cx),
        }
    }

    fn remove_line(&self, added: &Added, cx: &App) -> Line {
        let (text, end) = if self.asks {
            (words::REMOVE_PLUGIN_QUESTION, words::REMOVE_FOLDER)
        } else {
            (words::REMOVE_PLUGIN, words::NO_STATUS)
        };
        let below = if added.package().is_some() {
            words::ANSWERS_GO
        } else {
            words::SONGS_STAY
        };
        let [text, end, below] = [text, end, below].map(|text| text.get(cx).to_owned());
        Line { text, end, below }
    }

    /// The rows of the list, or of the page of a plugin.
    fn lines(&self, cx: &App) -> Vec<Line> {
        let Some(added) = self.opened(cx) else {
            return self.list_lines(cx);
        };
        let items = self.items(&added, cx).into_iter();
        items
            .map(|item| self.item_line(&added, &item, cx))
            .collect()
    }

    /// What somebody reads before a plugin is added. What matters most comes first, so that it is in sight.
    fn offer_lines(&self, added: &Added, cx: &App) -> Vec<String> {
        let plugins = self.plugins.read(cx);
        // Words of the plugin never stand in front of what we say on a line.
        let about = [words::kind_offered(added), words::made_by(added)];
        let mut lines = about.map(|line| line.get(cx)).to_vec();
        for old in plugins.replaced_by(added) {
            lines.push(words::takes_place_of(old).get(cx));
            if old.maker() != added.maker() {
                lines.push(words::other_maker(old, added).get(cx));
            }
        }
        if plugins.has(added) {
            lines.push(words::ALREADY_THERE.get(cx).to_owned());
        }
        lines.extend(self.lines_of_script(added, cx));
        lines.extend(self.lines_of_uses(added, cx));
        lines.extend(self.lines_of_taken(added, cx));
        lines
    }

    /// What its script hears, and who has to go for it, or that it has no room.
    fn lines_of_script(&self, added: &Added, cx: &App) -> Vec<String> {
        let Some(place) = added.place() else {
            return Vec::new();
        };
        let plugins = self.plugins.read(cx);
        let gone = plugins.goes_for(added, cx);
        let gone = gone.map(|other| words::goes_for(place, &other.name()).get(cx));
        let stays_off = plugins.has_no_room(added, cx).then_some(words::STAYS_OFF);
        let ours = [Some(words::SCRIPT_HEARS), stays_off].into_iter().flatten();
        let ours = ours.map(|text| text.get(cx).to_owned());
        ours.chain(gone).collect()
    }

    /// Each thing that it may use after a yes, or that it uses nothing.
    fn lines_of_uses(&self, added: &Added, cx: &App) -> Vec<String> {
        if added.uses().is_empty() {
            let with = added.reader().map_or(&[][..], |about| &about.with);
            return vec![words::uses_nothing(with).get(cx)];
        }
        let plugins = self.plugins.read(cx);
        let line = |wanted: &Use| {
            let what = words::may_use(wanted);
            let what = match plugins.compare(added, wanted, cx) {
                Compared::New => words::before(words::NEW_USE, &what),
                Compared::TakenBack => words::before(words::STILL_NO, &what),
                Compared::NotYet => words::before(words::NOT_YET, &what),
                Compared::Same => what,
            };
            what.get(cx)
        };
        added.uses().iter().map(line).collect()
    }

    /// The files that it takes from other plugins.
    fn lines_of_taken(&self, added: &Added, cx: &App) -> Vec<String> {
        let mut on = self.readers_on(cx);
        on.retain(|one| one.hash != added.hash && !added.is_version_of(one));
        let line = |other: &Added| {
            let both = added.shares(other);
            let text = (!both.is_empty()).then(|| words::read_instead(&both, &other.name(), false));
            text.map(|text| text.get(cx))
        };
        on.into_iter().filter_map(line).collect()
    }

    /// Those that read songs and are on, with the one that was turned on last at the end.
    fn readers_on<'a>(&self, cx: &'a App) -> Vec<&'a Added> {
        let added = self.plugins.read(cx).added();
        let on = self.host.read(cx).readers();
        on.iter()
            .filter_map(|hash| added.iter().find(|one| one.hash == *hash))
            .collect()
    }

    /// The sentence at the bottom, and whether it is about trouble.
    fn said(&self, cx: &App) -> Option<(String, bool)> {
        let plugins = self.plugins.read(cx);
        if let Some(refusal) = plugins.refusal() {
            return Some((words::refused_plugin(refusal).get(cx), true));
        }
        if let Some(versions) = plugins.replaced() {
            return Some((words::took_place_of(versions).get(cx), false));
        }
        let host = self.host.read(cx);
        let current = self.current(cx);
        let hash = current.as_ref().map(|added| added.hash.as_str());
        if hash.is_some_and(|hash| host.is_reader_lost(hash)) {
            return Some((words::COPY_LOST.get(cx).to_owned(), true));
        }
        if hash.is_some_and(|hash| host.has_given_up(hash)) {
            return Some((words::GIVEN_UP.get(cx).to_owned(), true));
        }
        if host.are_plugins_off() && !plugins.added().is_empty() {
            return Some((words::all_plugins(true).get(cx), false));
        }
        let other = self.other_reader(&current?, cx);
        other.map(|other| (other.get(cx), false))
    }

    /// Who reads the files of this one, when that is another plugin.
    fn other_reader(&self, added: &Added, cx: &App) -> Option<Text<String>> {
        let on = self.readers_on(cx);
        let place = on.iter().position(|one| one.hash == added.hash)?;
        let mut taken = on[place + 1..].iter().rev().filter_map(|other| {
            let both = added.shares(other);
            (!both.is_empty()).then(|| words::read_instead(&both, &other.name(), true))
        });
        taken.next()
    }

    fn title(&self, cx: &App) -> String {
        if self.has_offer(cx) {
            return words::ADD_QUESTION.get(cx).to_owned();
        }
        let name = self.opened(cx).map(|added| added.name().get(cx));
        name.unwrap_or_else(|| words::PLUGINS.get(cx).to_owned())
    }

    fn hints(&self, cx: &App) -> Vec<(&'static str, Text)> {
        if self.has_offer(cx) {
            return vec![
                (words::ENTER_KEY, words::ADD),
                (words::ESCAPE_KEY, words::DO_NOT_ADD),
                (words::UP_DOWN_KEYS, words::READ_ON),
            ];
        }
        if self.field.is_some() {
            return vec![
                (words::ENTER_KEY, words::SAVE),
                (words::ESCAPE_KEY, words::BACK),
            ];
        }
        vec![
            (words::ENTER_KEY, words::CHOOSE),
            (words::ARROW_KEYS, words::CHANGE),
            (words::ESCAPE_KEY, words::BACK),
        ]
    }
}

/// What a plugin says about itself. None of it is ours, so it stands apart.
fn own_words(added: &Added, cx: &App) -> Vec<String> {
    if let Some(about) = added.package() {
        let page = about.page.as_deref().map(read_more);
        let license = words::before(words::LICENSE, &about.license.clone().into());
        let texts = [Some(words::line(&about.about)), Some(license), page];
        return texts
            .into_iter()
            .flatten()
            .map(|text| text.get(cx))
            .collect();
    }
    let page = added.reader().map(|about| about.page.as_str());
    let page = page.filter(|page| !page.is_empty());
    page.map(|page| read_more(page).get(cx))
        .into_iter()
        .collect()
}

fn read_more(page: &str) -> Text<String> {
    words::before(words::READ_MORE, &page.to_owned().into())
}

/// An answer as people read it.
fn shown_answer(question: &Question, answer: &str) -> Text<String> {
    match &question.kind {
        Kind::Switch => words::on_or_off(answer == "on").into(),
        Kind::Choice(choices) => {
            let mut choices = choices.iter();
            let choice = choices.find(|(id, _)| id == answer);
            choice.map_or_else(|| answer.to_owned().into(), |(_, name)| words::line(name))
        }
        Kind::Text if answer.is_empty() => words::NO_ANSWER.into(),
        Kind::Text | Kind::Number { .. } => answer.to_owned().into(),
    }
}

impl Render for PluginsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = title_bar::room(window);
        let text_size = theme::text_size(room);
        let corner = countdown::corner(room);
        let title = div()
            .debug_selector(|| "plugins title".to_owned())
            .child(self.title(cx));
        // Here, nothing that a plugin says can move it out of sight.
        let warning = self.has_offer(cx).then(|| {
            let warning = div().debug_selector(|| "offer warning".to_owned());
            warning.child(words::NOT_CHECKED.get(cx))
        });
        let body = match self.plugins.read(cx).offer() {
            Some(offer) => self.render_offer(offer, text_size, cx).into_any_element(),
            None => self.render_rows(text_size, room.width, window, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::background(cx))
            .text_color(theme::text(cx))
            .font(theme::text_font(cx))
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .child(
                div()
                    .flex_none()
                    .p(text_size)
                    .pr(corner)
                    .bg(theme::surface(cx))
                    .child(title)
                    .children(warning),
            )
            .child(div().flex_1().min_h_0().py(text_size / 2.).child(body))
            .child(self.render_foot(text_size, cx))
    }
}

impl PluginsPage {
    fn render_offer(&self, offer: &Offer, text_size: Pixels, cx: &App) -> Stateful<gpui::Div> {
        let added = &offer.added;
        let line = |(place, text): (usize, String)| {
            let line = div().debug_selector(|| format!("offer {place}"));
            line.child(text)
        };
        let own = own_words(added, cx);
        let own_line = |(place, text): (usize, String)| {
            let line = div().debug_selector(|| format!("own {place}"));
            line.child(text)
        };
        let own = (!own.is_empty()).then(|| {
            div()
                .debug_selector(|| "own".to_owned())
                .flex()
                .flex_col()
                .gap(text_size / 3.)
                .mt(text_size / 2.)
                .pl(text_size)
                .border_l_2()
                .border_color(theme::muted(cx))
                .text_color(theme::muted(cx))
                .text_size(text_size * OWN)
                .child(words::SAYS_ITSELF.get(cx))
                .children(own.into_iter().enumerate().map(own_line))
        });
        div()
            .id("offer")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(text_size)
            .flex()
            .flex_col()
            .gap(text_size / 3.)
            .child(
                div()
                    .debug_selector(|| "offer name".to_owned())
                    .flex_none()
                    .text_size(text_size * 1.3)
                    .text_color(theme::accent(cx))
                    .child(added.name().get(cx)),
            )
            .children(
                self.offer_lines(added, cx)
                    .into_iter()
                    .enumerate()
                    .map(line),
            )
            .children(own)
    }

    /// The lines, each as large as it fits.
    fn sized(&self, text_size: Pixels, width: Pixels, window: &Window, cx: &App) -> Vec<Sized> {
        let room = width * (1. - END) - text_size * 4.;
        let fitting = |text: &str, usual: Pixels| {
            theme::fitting(text, usual, text_size * SMALLEST, room, window, cx)
        };
        let lines = self.lines(cx).into_iter();
        lines
            .map(|line| Sized {
                text_size: fitting(&line.text, text_size),
                below_size: fitting(&line.below, text_size * BELOW),
                line,
            })
            .collect()
    }

    fn render_rows(
        &self,
        text_size: Pixels,
        width: Pixels,
        window: &Window,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let lines = self.sized(text_size, width, window, cx);
        let selection = self
            .open
            .as_ref()
            .map_or(&self.list, |(_, selected)| selected);
        let length = lines.len();
        let row = move |this: &Self, place, part, cx: &Context<Self>| {
            this.render_row(place, part, &lines[place], text_size, cx)
        };
        selection.render_parts("plugin", length, cx, row)
    }

    fn render_row(
        &self,
        place: usize,
        part: Part,
        line: &Sized,
        text_size: Pixels,
        cx: &Context<Self>,
    ) -> Stateful<gpui::Div> {
        let selection = self
            .open
            .as_ref()
            .map_or(&self.list, |(_, selected)| selected);
        let look = Look::new(place == selection.place(), true);
        let click = Self::select;
        let row = match part {
            Part::Row => row(place, look, text_size, cx, click, Self::choose),
            Part::Line => line_row(place, look, text_size, cx, click, Self::choose),
        };
        let Sized {
            line,
            text_size: size,
            below_size,
        } = line;
        let muted = look.color(theme::muted(cx), cx);
        // All rows of the list are as high as each other, whatever the size of their text.
        let height = text_size * theme::LINE_HEIGHT;
        let row = row.items_center();
        let field = self.field().filter(|_| look == Look::Selected);
        match (part, field) {
            (Part::Row, _) => {
                let text = wide(line.text.clone(), look.color(theme::text(cx), cx));
                row.child(text.h(height).line_height(height).text_size(*size))
                    .child(narrow(line.end.clone(), END, muted))
            }
            // Its own colours are for the background of a page.
            (Part::Line, Some(field)) => row.child(
                div()
                    .flex_1()
                    .px(text_size / 2.)
                    .bg(theme::background(cx))
                    .text_color(theme::text(cx))
                    .child(
                        div()
                            .debug_selector(|| "answer".to_owned())
                            .child(field.clone()),
                    ),
            ),
            (Part::Line, None) => {
                let below = wide(line.below.clone(), muted);
                row.child(below.h(height).line_height(height).text_size(*below_size))
            }
        }
    }

    fn select(&mut self, place: usize, cx: &mut Context<Self>) {
        let selection = self
            .open
            .as_mut()
            .map_or(&mut self.list, |(_, selected)| selected);
        // A double click starts with this, and may be the answer.
        if place != selection.place() {
            selection.select(place);
            (self.asks, self.field) = (false, None);
            if self.open.is_none() {
                self.selected = self.selected(cx).map(|added| added.hash);
            }
            self.plugins.update(cx, |plugins, _| plugins.go_on());
        }
        cx.notify();
    }

    fn render_foot(&self, text_size: Pixels, cx: &App) -> gpui::Div {
        let said = self.said(cx).map(|(text, is_trouble)| {
            let color = if is_trouble {
                theme::danger(cx)
            } else {
                theme::muted(cx)
            };
            div().text_color(color).child(text)
        });
        let keys = self.hints(cx).into_iter();
        let waits = self.has_offer(cx) && !self.has_rested(cx);
        let keys = keys.map(|(key, does)| {
            let is_quiet = waits && key == words::ENTER_KEY;
            div()
                .flex_none()
                .when(is_quiet, |hint| hint.text_color(theme::muted(cx)))
                .child(hint(key, does.get(cx), cx))
        });
        div()
            .flex_none()
            .debug_selector(|| "foot".to_owned())
            .px(text_size)
            .py(text_size / 2.)
            .children(said)
            .child(hints(text_size).children(keys))
    }
}

/// What the tests of the window look at.
#[cfg(test)]
impl PluginsPage {
    pub fn shown_lines(&self, cx: &App) -> Vec<Line> {
        self.lines(cx)
    }

    /// The question as people read it, or nothing.
    pub fn shown_offer(&self, cx: &App) -> Vec<String> {
        let Some(offer) = self.plugins.read(cx).offer() else {
            return Vec::new();
        };
        let own = own_words(&offer.added, cx);
        let heading = (!own.is_empty()).then_some(words::SAYS_ITSELF);
        let [warning, heading] =
            [Some(words::NOT_CHECKED), heading].map(|text| text.map(|it| it.get(cx).to_owned()));
        let lines = warning
            .into_iter()
            .chain(self.offer_lines(&offer.added, cx));
        lines.chain(heading).chain(own).collect()
    }

    pub fn shown_foot(&self, cx: &App) -> Option<(String, bool)> {
        self.said(cx)
    }

    pub fn shown_title(&self, cx: &App) -> String {
        self.title(cx)
    }

    /// Whether every text of the rows is as narrow as its room.
    pub fn fits(&self, window: &Window, cx: &App) -> bool {
        let room = title_bar::room(window);
        let text_size = theme::text_size(room);
        let width = room.width * (1. - END) - text_size * 4.;
        self.sized(text_size, room.width, window, cx)
            .iter()
            .all(|it| {
                let text = theme::width(&it.line.text, it.text_size, window, cx);
                let below = theme::width(&it.line.below, it.below_size, window, cx);
                text <= width && below <= width && it.below_size < text_size
            })
    }
}
