//! Programs on this computer that hear the party and act in it: the switch for the server, its code, and who comes in.

use async_channel::Receiver;
use gpui::{App, AppContext, Context, Entity, Subscription, Task};
use qaraoke_plugins::script::Script;
use qaraoke_remote::{ProgramCode, Programs as Server};

use crate::{host::Host, scripts::Scripts, settings_page::OFF};

/// The setting that says whether they can come in. It is there once somebody has read what they can do.
const PROGRAMS: &str = "programs";

/// The one with the code. It stays until somebody wants another one, because it is written into each program.
const CODE: &str = "programs_code";

/// Lets programs in while somebody wants that. Unlike phones, they come back at the next start: nobody is there to scan
/// something for a lamp, and nobody but this computer can reach them.
pub struct Programs {
    host: Entity<Host>,
    scripts: Entity<Scripts>,
    /// 0 lets the system choose, for tests.
    port: u16,
    state: State,
    /// How many are in.
    count: usize,
    /// Closes the port that was open last. The next start waits for it, because it needs the same one.
    closing: Option<Task<()>>,
    _subscriptions: [Subscription; 3],
}

enum State {
    Off,
    /// The port is not free. Nobody tries again until somebody turns it off and on, or until the next start.
    Refused,
    /// It always goes on to the end, so that the port has one owner.
    Starting {
        _start: Task<()>,
    },
    On(Open),
}

struct Open {
    server: Server,
    joined: Receiver<Script>,
    _joining: Task<()>,
}

/// What the settings say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramsNow {
    Off,
    /// Somebody wants them, but turned all plugins off, and these with them.
    OffWithPlugins,
    Refused,
    Starting,
    /// So many are in.
    On(usize),
}

/// Whether somebody has turned them on, also while all plugins are off.
pub fn are_wanted(host: &Host) -> bool {
    let wanted = host.setting(PROGRAMS);
    wanted.is_some_and(|wanted| wanted != OFF)
}

impl Programs {
    pub fn new(
        host: Entity<Host>,
        scripts: Entity<Scripts>,
        port: u16,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            _subscriptions: [
                // The settings are there when the library is, and the switch for all plugins is there too.
                cx.observe(&host, |this, _, cx| this.follow(cx)),
                cx.observe(&scripts, |this, scripts, cx| {
                    let count = scripts.read(cx).programs();
                    if std::mem::replace(&mut this.count, count) != count {
                        cx.notify();
                    }
                }),
                cx.on_app_quit(|this, cx| {
                    this.stop(cx);
                    async {}
                }),
            ],
            host,
            scripts,
            port,
            state: State::Off,
            count: 0,
            closing: None,
        }
    }

    fn is_wanted(&self, cx: &App) -> bool {
        are_wanted(self.host.read(cx))
    }

    pub fn now(&self, cx: &App) -> ProgramsNow {
        if !self.is_wanted(cx) {
            return ProgramsNow::Off;
        }
        match self.state {
            State::Off => ProgramsNow::OffWithPlugins,
            State::Refused => ProgramsNow::Refused,
            State::Starting { .. } => ProgramsNow::Starting,
            State::On(_) => ProgramsNow::On(self.count),
        }
    }

    /// Whether somebody has read what they can do.
    pub fn is_told(&self, cx: &App) -> bool {
        self.host.read(cx).setting(PROGRAMS).is_some()
    }

    /// What a program opens, when they can come in now.
    pub fn address(&self) -> Option<String> {
        match &self.state {
            State::On(open) => Some(open.server.address()),
            _ => None,
        }
    }

    /// The code that is good, when there is one.
    pub fn code(&self, cx: &App) -> Option<ProgramCode> {
        ProgramCode::read(self.host.read(cx).setting(CODE)?)
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        let is_on = !self.is_wanted(cx);
        self.keep(PROGRAMS, if is_on { "on" } else { OFF }, cx);
        self.follow(cx);
        cx.notify();
    }

    /// Sends all of them away at once, and has a new code for the ones that may come back.
    pub fn change_code(&mut self, cx: &mut Context<Self>) {
        let State::On(open) = &self.state else {
            return;
        };
        let Ok(code) = ProgramCode::new() else {
            // untested: only a system without random numbers does this
            return;
        };
        open.server.change_code(code);
        self.keep(CODE, &code.to_string(), cx);
        self.send_away(cx);
        cx.notify();
    }

    fn keep(&self, name: &str, value: &str, cx: &mut Context<Self>) {
        self.host
            .update(cx, |host, _| host.set_setting(name, value));
    }

    /// Opens or closes the port, as the settings say now.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let is_wanted = self.is_wanted(cx) && !self.host.read(cx).are_plugins_off();
        match self.state {
            State::Off if is_wanted => self.start(cx),
            State::Refused | State::On(_) if !is_wanted => self.stop(cx),
            _ => return,
        }
        cx.notify();
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        let Some(code) = self.code(cx).or_else(|| ProgramCode::new().ok()) else {
            // untested: only a system without random numbers does this
            self.state = State::Refused;
            return;
        };
        self.keep(CODE, &code.to_string(), cx);
        let (sender, joined) = async_channel::unbounded();
        let (news, port, closing) = (self.scripts.read(cx).news(), self.port, self.closing.take());
        let open = move || {
            let (script, outside) = Script::outside(news.clone());
            // Without the app, this end is gone and the program with it.
            let _ = sender.try_send(script);
            outside
        };
        let server = cx.background_spawn(async move {
            if let Some(closing) = closing {
                closing.await;
            }
            Server::start(port, code, open)
        });
        let start = cx.spawn(async move |this, cx| {
            let server = server.await;
            let _ = this.update(cx, |this, cx| {
                this.state = match server {
                    Ok(server) => State::On(Open {
                        server,
                        _joining: this.let_in(joined.clone(), cx),
                        joined,
                    }),
                    Err(_) => State::Refused,
                };
                // Somebody may have changed their mind meanwhile.
                this.follow(cx);
                cx.notify();
            });
        });
        self.state = State::Starting { _start: start };
    }

    fn let_in(&self, joined: Receiver<Script>, cx: &Context<Self>) -> Task<()> {
        let scripts = self.scripts.downgrade();
        cx.spawn(async move |_, cx| {
            while let Ok(program) = joined.recv().await
                && let Ok(()) = scripts.update(cx, |it, cx| it.let_program_in(program, cx))
            {
            }
        })
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        if let State::On(open) = &self.state {
            open.server.close();
            self.send_away(cx);
        }
        if let State::On(open) = std::mem::replace(&mut self.state, State::Off) {
            // Its thread needs a moment to end, which can be longer than a frame.
            self.closing = Some(cx.background_spawn(async move { drop(open.server) }));
        }
    }

    /// Also those that have just come in with the code before.
    fn send_away(&self, cx: &mut Context<Self>) {
        if let State::On(open) = &self.state {
            while let Ok(program) = open.joined.try_recv() {
                drop(program);
            }
        }
        self.scripts.update(cx, Scripts::send_programs_away);
    }
}
