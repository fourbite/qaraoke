//! Phones that ask for songs: the switch for the server, its code, and the party that it sees.

use std::{path::Path, sync::Arc, time::Duration};

use async_channel::{Receiver, Sender};
use gpui::{App, Context, Entity, Pixels, Subscription, Task, Window, div, prelude::*};
use qaraoke_library::{QueueEntry, Song, Songs};
use qaraoke_plugins::script::What;
use qaraoke_remote::{
    Ask, Home, Message, Panel, Party, Place, Queue, Remote, Search, Sent, StartError,
};
use qrcodegen::QrCode;

use crate::{host::Host, qr, scripts::Scripts, theme, title_bar, words};

/// Between two looks whether the network is still there and how many phones are.
const LOOK: Duration = Duration::from_secs(3);

/// After each request, so that many at once leave time for the lyrics.
const PAUSE: Duration = Duration::from_millis(1);

/// The setting that says that somebody has read who can use it. Whether it is on is never kept.
const TOLD: &str = "phones_told";

/// What the server needs of the computer. Tests hand in their own.
pub trait Network: Send + Sync {
    fn start(&self, ask: Box<dyn Fn(Ask) + Send + Sync>) -> Result<Remote, StartError>;

    /// Whether this computer is still in the network of the server.
    fn is_there(&self, home: Home) -> bool;
}

pub struct HomeNetwork;

impl Network for HomeNetwork {
    // untested: opens a port for everybody in the network of the computer that runs the test
    fn start(&self, ask: Box<dyn Fn(Ask) + Send + Sync>) -> Result<Remote, StartError> {
        Remote::start(ask) // untested: the same
    }

    // untested: `Home` has the test
    fn is_there(&self, home: Home) -> bool {
        home.is_there() // untested: the same
    }
}

/// Why phones cannot join, although somebody wanted that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPhones {
    /// This computer is in no home network.
    NoNetwork,
    /// It is in one, but that may be a VPN.
    Unknown,
    /// The system does not let the app listen.
    Refused,
    /// The network went, or it is another one now.
    Lost,
}

impl From<StartError> for NoPhones {
    fn from(error: StartError) -> Self {
        match error {
            StartError::NoHomeNetwork => Self::NoNetwork,
            StartError::UnknownNetwork => Self::Unknown,
            StartError::System(_) => Self::Refused,
        }
    }
}

/// Lets phones ask for songs while somebody wants that. It is off at every start.
pub struct Phones {
    host: Entity<Host>,
    scripts: Entity<Scripts>,
    network: Arc<dyn Network>,
    state: State,
    /// How many phones there are, when they can join now.
    count: Option<usize>,
    /// Closes the port that was open last. The next start waits for it, so that it can have the same one.
    closing: Option<Task<()>>,
    _quit: Subscription,
}

enum State {
    Off(Option<NoPhones>),
    Starting {
        /// Not after somebody turned it off again before it was on.
        is_wanted: bool,
        _start: Task<()>,
    },
    On(Open),
}

struct Open {
    remote: Remote,
    address: String,
    code: Option<QrCode>,
    _tasks: [Task<()>; 2],
}

impl Phones {
    pub fn new(
        host: Entity<Host>,
        scripts: Entity<Scripts>,
        network: Arc<dyn Network>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            host,
            scripts,
            network,
            state: State::Off(None),
            count: None,
            closing: None,
            _quit: cx.on_app_quit(|this, _| {
                this.state = State::Off(None);
                async {}
            }),
        }
    }

    /// Whether somebody wants phones to join. They can a moment later.
    pub fn is_on(&self) -> bool {
        match self.state {
            State::Off(_) => false,
            State::Starting { is_wanted, .. } => is_wanted,
            State::On(_) => true,
        }
    }

    pub fn trouble(&self) -> Option<NoPhones> {
        match self.state {
            State::Off(why) => why,
            _ => None,
        }
    }

    pub fn forget_trouble(&mut self, cx: &mut Context<Self>) {
        if self.trouble().is_some() {
            self.state = State::Off(None);
            cx.notify();
        }
    }

    fn open(&self) -> Option<&Open> {
        match &self.state {
            State::On(open) => Some(open),
            _ => None,
        }
    }

    /// What a phone opens, when phones can join now.
    pub fn address(&self) -> Option<&str> {
        self.open().map(|open| &*open.address)
    }

    /// How many phones there are, when they can join now.
    pub fn count(&self) -> Option<usize> {
        self.count
    }

    /// Whether somebody has read who can use it.
    pub fn is_told(&self, cx: &App) -> bool {
        self.host.read(cx).setting(TOLD).is_some()
    }

    pub fn keep_told(&self, cx: &mut Context<Self>) {
        self.host
            .update(cx, |host, _| host.set_setting(TOLD, "yes"));
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        match &mut self.state {
            State::Off(_) => self.start(cx),
            State::Starting { is_wanted, .. } => *is_wanted = !*is_wanted,
            State::On(_) => self.stop(None, cx),
        }
        cx.notify();
    }

    /// Sends all phones away at once, and has a new code for the ones that may come back. Gives whether there was
    /// something to do.
    pub fn change_code(&mut self, cx: &mut Context<Self>) -> bool {
        let State::On(open) = &mut self.state else {
            return false;
        };
        if open.remote.change_code().is_ok() {
            open.follow_code();
        } else {
            // untested: only a system without random numbers does this
            self.stop(Some(NoPhones::Refused), cx);
        }
        self.count_phones(cx);
        cx.notify();
        true
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        let (network, closing) = (self.network.clone(), self.closing.take());
        // The server has a limit for requests that wait.
        let (sender, asks) = async_channel::unbounded();
        let remote = cx.background_spawn(async move {
            if let Some(closing) = closing {
                closing.await;
            }
            network.start(Box::new(move |ask| _ = sender.try_send(ask)))
        });
        let start = cx.spawn(async move |this, cx| {
            let remote = remote.await;
            let _ = this.update(cx, |this, cx| this.started(remote, asks, cx));
        });
        self.state = State::Starting {
            is_wanted: true,
            _start: start,
        };
    }

    fn started(
        &mut self,
        remote: Result<Remote, StartError>,
        asks: Receiver<Ask>,
        cx: &mut Context<Self>,
    ) {
        let is_wanted = self.is_on();
        self.state = match remote {
            Ok(remote) => {
                let (sender, searches) = async_channel::unbounded();
                // It ends when nobody can send another one.
                cx.background_spawn(search(searches)).detach();
                let mut open = Open {
                    address: String::new(),
                    code: None,
                    _tasks: [
                        Self::answer(asks, sender, cx),
                        self.keep_looking(remote.home(), cx),
                    ],
                    remote,
                };
                open.follow_code();
                State::On(open)
            }
            Err(error) => State::Off(is_wanted.then(|| error.into())),
        };
        if !is_wanted {
            self.stop(None, cx);
        }
        self.count_phones(cx);
        cx.notify();
    }

    fn stop(&mut self, why: Option<NoPhones>, cx: &mut Context<Self>) {
        if let State::On(open) = std::mem::replace(&mut self.state, State::Off(why)) {
            open.remote.close();
            // Its thread needs a moment to end, which can be longer than a frame.
            let remote = open.remote;
            self.closing = Some(cx.background_spawn(async move { drop(remote) }));
        }
        self.count_phones(cx);
    }

    /// Answers one phone after the other.
    fn answer(
        asks: Receiver<Ask>,
        searches: Sender<(Search, Songs)>,
        cx: &Context<Self>,
    ) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while let Ok(ask) = asks.recv().await
                && let Ok(()) = this.update(cx, |this, cx| this.grant(ask, &searches, cx))
            {
                cx.background_executor().timer(PAUSE).await;
            }
        })
    }

    /// A search goes through all songs, which can take longer than a frame of the lyrics, so it goes elsewhere.
    fn grant(&mut self, ask: Ask, searches: &Sender<(Search, Songs)>, cx: &mut Context<Self>) {
        match ask {
            Ask::Search(search) => {
                let songs = self.host.read(cx).songs();
                let _ = searches.try_send((search, songs));
            }
            Ask::Party(ask) => {
                let scripts = &self.scripts;
                self.host.update(cx, |host, cx| {
                    ask.answer(&mut HostParty { host, scripts, cx });
                });
            }
        }
        self.count_phones(cx);
    }

    fn keep_looking(&self, home: Home, cx: &Context<Self>) -> Task<()> {
        let network = self.network.clone();
        cx.spawn(async move |this, cx| {
            let mut is_there = true;
            while let Ok(()) = this.update(cx, |this, cx| this.looked(is_there, cx)) {
                cx.background_executor().timer(LOOK).await;
                let network = network.clone();
                let look = cx.background_spawn(async move { network.is_there(home) });
                is_there = look.await;
            }
        })
    }

    fn looked(&mut self, is_there: bool, cx: &mut Context<Self>) {
        if is_there {
            self.count_phones(cx);
        } else {
            // Not again by itself: the next network may be one with strangers in it.
            self.stop(Some(NoPhones::Lost), cx);
            cx.notify();
        }
    }

    fn count_phones(&mut self, cx: &mut Context<Self>) {
        let count = self.open().map(|open| open.remote.phones());
        if std::mem::replace(&mut self.count, count) != count {
            cx.notify();
        }
    }

    /// The code as a phone reads it, when phones can join now.
    pub fn render_code(&self, width: Pixels, window: &Window) -> Option<impl IntoElement + use<>> {
        let code = self.open()?.code.clone()?;
        Some(qr::render(code, width, window.scale_factor()))
    }

    /// A small code with what it is for below it, for a screen that people look at while nobody sings.
    pub fn invite(&self, window: &Window, cx: &App) -> Option<gpui::Div> {
        let height = title_bar::room(window).height;
        let code = self.render_code(height * 0.19, window)?;
        let invitation = div()
            .debug_selector(|| "phones".to_owned())
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .text_size(height * 0.03)
            .text_color(theme::muted(cx))
            .child(code)
            .child(words::PHONES_INVITED.get(cx));
        Some(invitation)
    }
}

impl Open {
    fn follow_code(&mut self) {
        self.address = self.remote.address();
        self.code = qr::code(&self.address);
    }
}

/// One after the other, so that they leave the computer to the song.
async fn search(searches: Receiver<(Search, Songs)>) {
    let found = |song: &Arc<Song>| qaraoke_remote::Song {
        path: song.path.clone(),
        title: song.title.clone(),
        artist: song.artist.clone(),
    };
    while let Ok((search, songs)) = searches.recv().await {
        search.answer(|text, most| songs.search(text, most).iter().map(found).collect());
    }
}

/// The party as phones see it.
struct HostParty<'a, 'b> {
    host: &'a mut Host,
    scripts: &'a Entity<Scripts>,
    cx: &'a mut Context<'b, Host>,
}

impl HostParty<'_, '_> {
    fn place(&self, entry: &QueueEntry) -> Place {
        let song = self.host.song(&entry.path);
        Place {
            id: entry.id,
            title: self.host.title(&entry.path),
            artist: song.and_then(|song| song.artist.clone()),
            singer: entry.singer.clone(),
        }
    }
}

impl Party for HostParty<'_, '_> {
    fn queue(&self) -> Queue {
        let waiting = self.host.waiting().iter();
        Queue {
            on: self.host.entry_on().map(|entry| self.place(entry)),
            waiting: waiting.map(|entry| self.place(entry)).collect(),
        }
    }

    fn add(&mut self, song: &Path, singer: &str) -> Option<u64> {
        self.host.add_for(song, singer, self.cx)
    }

    fn remove(&mut self, id: u64) {
        self.host.remove(id, self.cx);
    }

    fn panels(&self) -> Vec<Panel> {
        let on_phones = self.scripts.read(self.cx).on_phones();
        let panels = on_phones.map(|(number, name, it)| Panel {
            id: number as u64,
            thai: name.thai.clone(),
            english: name.english.clone(),
            buttons: it.buttons.clone(),
            write: it.write,
        });
        panels.collect()
    }

    fn tell(&mut self, message: &Message) -> bool {
        let (button, text) = match &message.what {
            Sent::Button(button) => (button.clone(), String::new()),
            Sent::Text(text) => (String::new(), text.clone()),
        };
        let name = message.name.clone();
        let what = What::Phone { button, text, name };
        let scripts = self.scripts.read(self.cx);
        scripts.hear_guest(message.to as usize, what, self.cx)
    }
}
