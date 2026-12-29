//! What the app asks of a Linux desktop. Most of it goes over D-Bus, to the services that GNOME and KDE both have.

use std::{
    env, fs,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use gpui::PlatformDisplay;
use pollster::block_on;
use serde::Serialize;
use zbus::{Connection, DynamicType, Message, OwnedVariant};

use crate::{displays::About, language::Language};

/// How long the interface waits for the desktop. An answer that comes later counts the next time.
const PATIENCE: Duration = Duration::from_millis(100);

/// On Wayland the identifier is made from the connector, such as HDMI-A-1. GPUI does not give its name.
// untested: only a real desktop has a display
pub fn about_display(display: &dyn PlatformDisplay) -> About {
    About {
        key: super::key(display),
        name: None,
    }
}

// untested: a test cannot change the variables of its own process. `language_from` has the tests
pub fn language() -> Language {
    language_from(|name| env::var(name).ok())
}

/// As all programs of the desktop find it: `LANGUAGE` is a list, and counts only when there is a locale.
fn language_from(variable: impl Fn(&str) -> Option<String>) -> Language {
    let filled = |name| variable(name).filter(|value| !value.is_empty());
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(filled)
        .unwrap_or_default();
    let has_locale = !["", "C", "POSIX"].contains(&locale.split('.').next().unwrap_or_default());
    let list = filled("LANGUAGE").filter(|_| has_locale);
    let first = list.as_deref().and_then(|list| list.split(':').next());
    Language::from_tag(first.unwrap_or(&locale))
}

/// The name and the version of the distribution. A kernel would say little to somebody who reads a report.
pub fn version() -> String {
    let about = fs::read_to_string("/etc/os-release");
    version_from(&about.unwrap_or_default())
}

fn version_from(about: &str) -> String {
    let value = |name| {
        let mut lines = about.lines();
        let value = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix('='));
        value.map(|value| value.trim_matches(['"', '\'']))
    };
    match (value("NAME"), value("VERSION_ID")) {
        (Some(name), Some(version)) => format!("{name} {version}"),
        // Some have no versions.
        (Some(name), None) => name.to_owned(),
        _ => "of unknown version".to_owned(),
    }
}

/// GPUI names a key by its place on an English keyboard when its letter is not a Latin one.
pub fn is_comma(_: &str) -> bool {
    false
}

// untested: only a real desktop answers. `packaging/linux/try.sh` runs the app on one
pub fn reduces_motion() -> bool {
    static LAST: AtomicBool = AtomicBool::new(false);
    follow(&LAST, || {
        block_on(async { ask_for_less_motion(session().await).await })
    })
}

/// Gives the answer, or the one before when it does not come in time.
fn follow(last: &'static AtomicBool, ask: impl FnOnce() -> bool + Send + 'static) -> bool {
    let (done, is_done) = mpsc::channel();
    thread::spawn(move || {
        last.store(ask(), Ordering::Relaxed);
        let _ = done.send(());
    });
    let _ = is_done.recv_timeout(PATIENCE);
    last.load(Ordering::Relaxed)
}

// untested: only a real desktop answers. `packaging/linux/try.sh` runs the app on one
async fn session() -> Option<Connection> {
    Connection::session().await.ok()
}

/// One setting is for this, and older desktops only have the one that turns all animations off.
async fn ask_for_less_motion(bus: Option<Connection>) -> bool {
    let Some(bus) = bus else {
        return false;
    };
    let motion = read(&bus, "org.freedesktop.appearance", "reduced-motion").await;
    if let Some(motion) = motion.and_then(|value| u32::try_from(value).ok()) {
        return motion == 1;
    }
    let animations = read(&bus, "org.gnome.desktop.interface", "enable-animations").await;
    animations.and_then(|value| bool::try_from(value).ok()) == Some(false)
}

async fn read(bus: &Connection, group: &str, name: &str) -> Option<OwnedVariant> {
    let setting = (group, name);
    let answer = bus.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.Settings"),
        "ReadOne",
        &setting,
    );
    answer.await.ok()?.body().deserialize().ok()
}

/// GPUI can only keep the whole computer from sleeping, and the display would go dark all the same.
pub struct DisplayOn {
    _until: mpsc::Sender<()>,
}

impl DisplayOn {
    // untested: only a real desktop answers. `packaging/linux/try.sh` runs the app on one
    pub fn new() -> Self {
        Self::on(session)
    }

    /// The desktop can take a while to answer, so a thread asks it, and stays until this is dropped.
    fn on<C: Future<Output = Option<Connection>>>(
        connect: impl FnOnce() -> C + Send + 'static,
    ) -> Self {
        let (until, is_over) = mpsc::channel();
        thread::spawn(move || {
            let Some(bus) = block_on(connect()) else {
                return;
            };
            // People can read the reason in the settings of some desktops.
            let asked = block_on(call(&bus, "Inhibit", &("Qaraoke", "Someone sings")));
            let number = asked.and_then(|answer| answer.body().deserialize::<u32>().ok());
            let _ = is_over.recv();
            // When the app crashes, the desktop sees the end of the connection and forgets it too.
            if let Some(number) = number {
                block_on(call(&bus, "UnInhibit", &number));
            }
        });
        Self { _until: until }
    }
}

async fn call<B: Serialize + DynamicType>(
    bus: &Connection,
    name: &str,
    body: &B,
) -> Option<Message> {
    let service = "org.freedesktop.ScreenSaver";
    let place = "/org/freedesktop/ScreenSaver";
    let answer = bus.call_method(Some(service), place, Some(service), name, body);
    answer.await.ok()
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        os::unix::net::UnixStream,
        sync::{Arc, Mutex},
        time::Instant,
    };

    use zbus::{Guid, connection::Builder, fdo, interface};

    use super::*;

    fn language_with(variables: &[(&str, &str)]) -> Language {
        language_from(|name| {
            let found = variables.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn the_language_is_the_one_of_the_desktop() {
        for thai in [
            &[("LANG", "th_TH.UTF-8")][..],
            &[("LANG", "en_US.UTF-8"), ("LC_MESSAGES", "th_TH.UTF-8")],
            &[("LC_MESSAGES", "en_US.UTF-8"), ("LC_ALL", "th_TH")],
            &[("LANG", "en_US.UTF-8"), ("LANGUAGE", "th:en")],
            // An empty one is none.
            &[("LC_ALL", ""), ("LANG", "th_TH.UTF-8"), ("LANGUAGE", "")],
        ] {
            assert_eq!(language_with(thai), Language::Thai, "{thai:?}");
        }
        for english in [
            &[][..],
            // The formats of Thailand, with texts in English.
            &[("LANG", "en_US.UTF-8"), ("LC_TIME", "th_TH.UTF-8")],
            &[("LANG", "th_TH.UTF-8"), ("LANGUAGE", "en_GB:th")],
            // Without a locale, no program looks at the list.
            &[("LANGUAGE", "th")],
            &[("LANG", "C.UTF-8"), ("LANGUAGE", "th")],
            &[("LANG", "POSIX"), ("LANGUAGE", "th")],
        ] {
            assert_eq!(language_with(english), Language::English, "{english:?}");
        }
    }

    #[test]
    fn the_version_is_the_one_of_the_distribution() {
        let ubuntu = "PRETTY_NAME=\"Ubuntu 26.04.1 LTS\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"26.04\"\n";
        assert_eq!(version_from(ubuntu), "Ubuntu 26.04");
        let fedora = "NAME='Fedora Linux'\nVERSION=\"43 (Workstation)\"\nVERSION_ID=43";
        assert_eq!(version_from(fedora), "Fedora Linux 43");
        assert_eq!(version_from("NAME=\"Arch Linux\"\n"), "Arch Linux");
        assert_eq!(version_from("VERSION_ID=1"), "of unknown version");
    }

    #[test]
    fn a_late_answer_counts_the_next_time() {
        static LAST: AtomicBool = AtomicBool::new(false);
        let (answer, answered) = mpsc::channel();
        assert!(!follow(&LAST, move || answered.recv().unwrap()));
        answer.send(true).unwrap();
        wait_until(|| LAST.load(Ordering::Relaxed));
        assert!(!follow(&LAST, || false));
        assert!(follow(&LAST, || true));
    }

    fn wait_until(is_so: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !is_so() {
            assert!(Instant::now() < end, "it never came");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// A desktop with these settings, which writes down who keeps its display on.
    #[derive(Clone, Default)]
    struct Desktop {
        settings: HashMap<&'static str, u32>,
        calls: Arc<Mutex<Vec<String>>>,
    }

    struct Settings(Desktop);

    #[interface(name = "org.freedesktop.portal.Settings")]
    impl Settings {
        fn read_one(&self, group: &str, name: &str) -> fdo::Result<OwnedVariant> {
            let value = self.0.settings.get(&*format!("{group} {name}"));
            let value = value.ok_or_else(|| fdo::Error::Failed("there is none".to_owned()))?;
            Ok(match name {
                "enable-animations" => OwnedVariant::from(*value == 1),
                _ => OwnedVariant::from(*value),
            })
        }
    }

    struct ScreenSaver(Desktop);

    #[interface(name = "org.freedesktop.ScreenSaver")]
    impl ScreenSaver {
        fn inhibit(&self, app: &str, reason: &str) -> u32 {
            let mut calls = self.0.calls.lock().unwrap();
            calls.push(format!("{app}: {reason}"));
            7
        }

        fn un_inhibit(&self, number: u32) {
            self.0.calls.lock().unwrap().push(format!("over: {number}"));
        }
    }

    impl Desktop {
        /// The connection of the app, and the end of the desktop.
        fn connect(&self) -> (Connection, Connection) {
            let (app, desktop) = UnixStream::pair().unwrap();
            let desktop = Builder::unix_stream(desktop)
                .server(Guid::generate())
                .p2p()
                .serve_at("/org/freedesktop/portal/desktop", Settings(self.clone()))
                .serve_at("/org/freedesktop/ScreenSaver", ScreenSaver(self.clone()));
            // Each waits for the other.
            let desktop = thread::spawn(|| block_on(desktop.build()).unwrap());
            let app = block_on(Builder::unix_stream(app).p2p().build()).unwrap();
            (app, desktop.join().unwrap())
        }

        fn wants_less_motion(settings: &[(&'static str, u32)]) -> bool {
            let desktop = Self {
                settings: settings.iter().copied().collect(),
                ..Self::default()
            };
            let (app, _desktop) = desktop.connect();
            block_on(ask_for_less_motion(Some(app)))
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    #[test]
    fn less_motion_is_what_the_desktop_says() {
        const MOTION: &str = "org.freedesktop.appearance reduced-motion";
        const ANIMATIONS: &str = "org.gnome.desktop.interface enable-animations";
        assert!(Desktop::wants_less_motion(&[(MOTION, 1)]));
        assert!(!Desktop::wants_less_motion(&[(MOTION, 0)]));
        assert!(Desktop::wants_less_motion(&[(ANIMATIONS, 0)]));
        assert!(!Desktop::wants_less_motion(&[(ANIMATIONS, 1)]));
        assert!(!Desktop::wants_less_motion(&[(MOTION, 0), (ANIMATIONS, 0)]));
        assert!(!Desktop::wants_less_motion(&[]));
        assert!(!block_on(ask_for_less_motion(None)));
    }

    #[test]
    fn the_display_is_kept_on_until_that_is_dropped() {
        let desktop = Desktop::default();
        let (app, _desktop) = desktop.connect();
        let kept = DisplayOn::on(|| async { Some(app) });
        wait_until(|| desktop.calls() == ["Qaraoke: Someone sings"]);
        drop(kept);
        wait_until(|| desktop.calls().len() == 2);
        assert_eq!(desktop.calls()[1], "over: 7");
        // Without a desktop there is nobody to ask, and nothing waits.
        drop(DisplayOn::on(|| async { None }));
    }
}
