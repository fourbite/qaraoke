//! What a speaker and a microphone have in common.

use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};

use cpal::{
    BufferSize, Device, ErrorKind, Host, StreamConfig, StreamInstant,
    traits::{DeviceTrait, HostTrait},
};

/// A device works many times a second. One that has not for this long is gone, also when the system never
/// says so. A wireless one may take a second or two to start.
const SILENCE: Duration = Duration::from_secs(5);

/// The start of the id of each device of a sound server on Linux: PipeWire, or PulseAudio before it.
const SERVER: &str = "pulseaudio:";

/// The time between two looks whether a device of the server is still there.
const LOOK: Duration = Duration::from_millis(500);

/// The devices of a connection: the id of each, and its number.
type Devices = BTreeSet<(String, u32)>;

static HOST: Kept<Host> = Kept(Mutex::new(None));

/// What everybody here asks for devices. A host of the server is a connection that can stay when the host is dropped,
/// and the server has 64 for all programs. So there is one for the whole process. This can take a moment.
// untested: without a server each host is as good as the next. `packaging/linux/try.sh` counts the connections
pub(crate) fn host() -> Arc<Host> {
    HOST.get(connected_devices, cpal::default_host)
}

/// What is there now. Only the server has a connection, and `None` is for one that has ended, or for another
/// system.
// untested: the computers of the tests have no server. `packaging/linux/try.sh` has one and starts it again
fn connected_devices(host: &Host) -> Option<Devices> {
    if !is_server(&format!("{}:", host.id())) {
        return None;
    }
    match host.devices() {
        Ok(devices) => Some(
            devices
                .filter_map(|it| Some((it.id().ok()?.to_string(), number(&it))))
                .collect(),
        ),
        Err(error) => (!is_gone(&error)).then(BTreeSet::new),
    }
}

/// Another error, such as a device that nobody can read, would come again with the next connection.
fn is_gone(error: &cpal::Error) -> bool {
    error.kind() == ErrorKind::StreamInvalidated
}

/// The number of the device that has this id now, or `None` when there is none, for [`SoundDevice::watch`].
// untested: the computers of the tests may have none
pub(crate) fn number_now(id: &str) -> Option<u32> {
    let id = id.parse().ok()?;
    host().device_by_id(&id).as_ref().map(number)
}

/// The server gives a device another number each time it comes, also under the same id. It is 0 on the other systems.
// untested: the computers of the tests have no server. `packaging/linux/try.sh` brings devices back at once
pub(crate) fn number(device: &Device) -> u32 {
    #[cfg(target_os = "linux")]
    if let cpal::platform::DeviceInner::PulseAudio(device) = device.as_inner() {
        return printed_number(&format!("{device:?}")).unwrap_or_default();
    }
    let _ = device;
    0
}

/// `cpal` shows the number only in what it prints for a programmer. Without it, only the id counts.
#[cfg(any(target_os = "linux", test))]
fn printed_number(device: &str) -> Option<u32> {
    let (_, rest) = device.split_once("Info { index: ")?;
    rest.split_once(',')?.0.parse().ok()
}

/// A connection, with the devices that were there when it was opened.
struct Kept<T>(Mutex<Option<(Arc<T>, Devices)>>);

impl<T> Kept<T> {
    /// Opens another one only when the old one has ended or the devices are not the same any more. PipeWire 1.0, which
    /// Ubuntu 24.04 has, lists a speaker that came later, but does not tell an old connection that it is the default.
    /// This holds the lock all the time, so that two threads never open two.
    fn get(&self, devices: impl Fn(&T) -> Option<Devices>, open: impl FnOnce() -> T) -> Arc<T> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let old = kept.take();
        let old = old.filter(|(it, known)| devices(it).as_ref() == Some(known));
        let (it, _) = kept.insert(old.unwrap_or_else(|| {
            let it = Arc::new(open());
            let known = devices(&it).unwrap_or_default();
            (it, known)
        }));
        it.clone()
    }
}

fn is_server(id: &str) -> bool {
    id.starts_with(SERVER)
}

/// A speaker or a microphone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundDevice {
    /// The same each time the device is connected.
    pub id: String,
    /// What the system calls it.
    pub name: String,
}

impl SoundDevice {
    pub(crate) fn new(device: &Device) -> Result<Self, cpal::Error> {
        let id = device.id()?.to_string();
        let name = match device.description() {
            Ok(description) => description.name().to_owned(),
            // untested: only a real device can keep its name to itself
            Err(_) => id.clone(),
        };
        Ok(Self { id, name })
    }

    /// The server has this one when there is no speaker, so that programs play on into nothing.
    pub(crate) fn is_nothing(&self) -> bool {
        self.id.strip_prefix(SERVER) == Some("auto_null")
    }

    /// The server moves the sound of a device that went to another one, or to none, and says nothing. So this looks
    /// for the device, until what it gives is dropped. One with another `number` was away between two looks. The other
    /// systems say it themselves.
    pub(crate) fn watch(
        &self,
        signs: &Signs,
        number: u32,
        number_now: impl Fn(&str) -> Option<u32> + Send + 'static,
    ) -> Option<Sender<()>> {
        let (id, signs) = (self.id.clone(), signs.clone());
        is_server(&self.id).then(|| {
            let (open, closed) = mpsc::channel();
            thread::spawn(move || {
                while closed.recv_timeout(LOOK) == Err(RecvTimeoutError::Timeout) {
                    if number_now(&id) != Some(number) {
                        return signs.fail();
                    }
                }
            });
            open
        })
    }

    // untested: the computers of the tests may have none
    pub(crate) fn all(devices: Result<impl Iterator<Item = Device>, cpal::Error>) -> Vec<Self> {
        let devices = devices.into_iter().flatten();
        devices
            .filter_map(|device| Self::new(&device).ok())
            .collect()
    }
}

/// The server also lists what each speaker plays as something to listen to. Nobody sings there.
pub(crate) fn is_microphone(id: &str) -> bool {
    !(is_server(id) && id.ends_with(".monitor"))
}

// untested: only a real device has a stream
pub(crate) fn stream_config(device: &Device, config: StreamConfig) -> StreamConfig {
    let id = device.id().map(|id| id.to_string());
    with_buffer_for(&id.unwrap_or_default(), config)
}

/// The server would keep two seconds of sound when nobody asks for less, and a new key would be heard only after
/// them. This is 25 milliseconds, twice.
fn with_buffer_for(id: &str, mut config: StreamConfig) -> StreamConfig {
    if is_server(id) {
        config.buffer_size = BufferSize::Fixed((config.sample_rate / 40).max(1));
    }
    config
}

/// What the audio thread says about the device.
#[derive(Clone, Default)]
pub(crate) struct Signs {
    has_failed: Arc<AtomicBool>,
    /// The time of the last sound, in nanoseconds of the clock of the device.
    last_sound: Arc<AtomicU64>,
}

impl Signs {
    pub fn says(&self, kind: ErrorKind) {
        self.has_failed
            .fetch_or(ends_stream(kind), Ordering::Relaxed);
    }

    pub fn fail(&self) {
        self.has_failed.store(true, Ordering::Relaxed);
    }

    pub fn has_failed(&self) -> bool {
        self.has_failed.load(Ordering::Relaxed)
    }

    pub fn had_sound(&self, at: Duration) {
        let nanos = u64::try_from(at.as_nanos()).unwrap_or(u64::MAX);
        self.last_sound.store(nanos, Ordering::Relaxed);
    }

    pub fn is_lost(&self, now: Duration) -> bool {
        let last_sound = Duration::from_nanos(self.last_sound.load(Ordering::Relaxed));
        self.has_failed() || now > last_sound + SILENCE
    }
}

/// The other kinds are notes about a stream that goes on. So is `DeviceChanged`, on macOS, but it plays
/// on another device then, which has a delay of its own. Windows ends the stream at that moment.
fn ends_stream(kind: ErrorKind) -> bool {
    !matches!(kind, ErrorKind::Xrun | ErrorKind::RealtimeDenied)
}

pub(crate) fn since_start(instant: StreamInstant) -> Duration {
    instant.duration_since(StreamInstant::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_some_errors_end_the_sound() {
        assert!(ends_stream(ErrorKind::DeviceNotAvailable));
        assert!(ends_stream(ErrorKind::StreamInvalidated));
        assert!(ends_stream(ErrorKind::DeviceChanged));
        assert!(!ends_stream(ErrorKind::Xrun));
        assert!(!ends_stream(ErrorKind::RealtimeDenied));
    }

    #[test]
    fn a_device_that_stops_working_is_lost() {
        let signs = Signs::default();
        let at = Duration::from_secs(100);
        signs.had_sound(at);
        // The sound of a slow speaker is heard later than now.
        assert!(!signs.is_lost(at - Duration::from_secs(1)));
        assert!(!signs.is_lost(at + SILENCE));
        assert!(signs.is_lost(at + SILENCE + Duration::from_nanos(1)));
        signs.had_sound(at + SILENCE);
        assert!(!signs.is_lost(at + SILENCE * 2));
    }

    #[test]
    fn a_time_counts_from_the_start_of_the_clock() {
        let time = since_start(StreamInstant::new(3, 500_000_000));
        assert_eq!(time, Duration::from_millis(3500));
    }

    fn device(id: &str) -> SoundDevice {
        SoundDevice {
            id: id.to_owned(),
            name: String::new(),
        }
    }

    fn ids(ids: &[&str]) -> Option<Devices> {
        Some(ids.iter().map(|&id| (id.to_owned(), 1)).collect())
    }

    #[test]
    fn a_connection_is_kept_while_the_devices_are_the_same() {
        let kept = Kept(Mutex::new(None));
        let never = || panic!("the old one is good");
        assert_eq!(*kept.get(|_| ids(&["a"]), || 1), 1);
        assert_eq!(*kept.get(|_| ids(&["a"]), never), 1);
        // One came, and one went.
        assert_eq!(*kept.get(|_| ids(&["a", "b"]), || 2), 2);
        assert_eq!(*kept.get(|_| ids(&["a", "b"]), never), 2);
        assert_eq!(*kept.get(|_| ids(&["b"]), || 3), 3);
        assert_eq!(*kept.get(|_| ids(&["b"]), never), 3);
        // It went and came back.
        let back = |_: &i32| Some(Devices::from([("b".to_owned(), 2)]));
        assert_eq!(*kept.get(back, || 4), 4);
        assert_eq!(*kept.get(back, never), 4);
    }

    #[test]
    fn a_connection_that_ended_is_opened_again() {
        let kept = Kept(Mutex::new(None));
        assert_eq!(*kept.get(|_| ids(&[]), || 1), 1);
        assert_eq!(*kept.get(|it| ids(&[]).filter(|_| *it != 1), || 2), 2);
        assert_eq!(*kept.get(|_| None, || 3), 3);
        // What has no connection is never kept.
        assert_eq!(*kept.get(|_| None, || 4), 4);
    }

    #[test]
    fn a_panic_while_it_opens_does_not_stop_the_next_one() {
        let kept = Kept(Mutex::new(None));
        let open = || kept.get(|_| None, || panic!("made by the test"));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(open)).is_err());
        assert_eq!(*kept.get(|_| None, || 1), 1);
    }

    #[test]
    fn only_a_connection_that_ended_is_gone() {
        assert!(is_gone(&ErrorKind::StreamInvalidated.into()));
        assert!(!is_gone(&ErrorKind::InvalidInput.into()));
    }

    #[test]
    fn some_devices_of_a_sound_server_are_none() {
        assert!(device("pulseaudio:auto_null").is_nothing());
        assert!(!device("pulseaudio:alsa_output.pci").is_nothing());
        assert!(!device("alsa:auto_null").is_nothing());
        assert!(!is_microphone("pulseaudio:alsa_output.pci.monitor"));
        assert!(is_microphone("pulseaudio:alsa_input.pci"));
        assert!(is_microphone("alsa:my.monitor"));
    }

    #[test]
    fn only_a_sound_server_is_asked_for_short_buffers() {
        let config = StreamConfig {
            channels: 2,
            sample_rate: 48_000,
            buffer_size: BufferSize::Default,
        };
        let size = |id, config| with_buffer_for(id, config).buffer_size;
        assert_eq!(size("pulseaudio:a", config), BufferSize::Fixed(1200));
        assert_eq!(size("alsa:default", config), BufferSize::Default);
        // The server takes every rate from 1 on, and no buffer without a frame.
        let slow = StreamConfig {
            sample_rate: 8,
            ..config
        };
        assert_eq!(size("pulseaudio:a", slow), BufferSize::Fixed(1));
    }

    /// Opens a device with the number 7, and looks for it until it is lost. Each look finds the next one of these.
    fn is_lost_after(found: &[Option<u32>]) {
        let signs = Signs::default();
        let (look, looks) = mpsc::channel();
        let number_now = move |id: &str| {
            assert_eq!(id, "pulseaudio:a");
            looks.recv().unwrap()
        };
        let watch = device("pulseaudio:a").watch(&signs, 7, number_now);
        for &number in found {
            assert!(!signs.has_failed());
            look.send(number).unwrap();
        }
        let end = std::time::Instant::now() + Duration::from_secs(20);
        while !signs.has_failed() {
            assert!(std::time::Instant::now() < end, "nobody looks");
            thread::sleep(Duration::from_millis(5));
        }
        assert!(watch.is_some());
    }

    #[test]
    fn a_device_that_the_server_does_not_have_any_more_is_lost() {
        is_lost_after(&[Some(7), None]);
        let signs = Signs::default();
        assert!(device("alsa:a").watch(&signs, 0, |_| None).is_none());
    }

    #[test]
    fn a_device_that_was_away_between_two_looks_is_lost() {
        is_lost_after(&[Some(7), Some(8)]);
    }

    #[test]
    fn the_number_of_a_device_is_in_what_cpal_prints() {
        let printed = r#"Source { client: Client("unix:/run/user/1000/pulse/native"), info: SourceInfo { index: 57, name: "a", owner_module_index: Some(3) } }"#;
        assert_eq!(printed_number(printed), Some(57));
        assert_eq!(printed_number("Source { name: 57, }"), None);
        assert_eq!(printed_number("SinkInfo { index: a, }"), None);
    }

    #[test]
    fn nobody_looks_for_a_device_that_was_closed() {
        let signs = Signs::default();
        let (asked, is_asked) = mpsc::channel();
        let watch = device("pulseaudio:a").watch(&signs, 7, move |_| {
            asked.send(()).ok()?;
            Some(7)
        });
        is_asked.recv().unwrap();
        drop(watch);
        // The thread ends, and what it asks with goes too.
        while is_asked.recv().is_ok() {}
        assert!(!signs.has_failed());
    }

    #[test]
    fn a_failure_stays() {
        let signs = Signs::default();
        signs.says(ErrorKind::Xrun);
        assert!(!signs.is_lost(Duration::ZERO));
        signs.says(ErrorKind::DeviceChanged);
        signs.says(ErrorKind::Xrun);
        assert!(signs.is_lost(Duration::ZERO));

        let signs = Signs::default();
        signs.fail();
        assert!(signs.has_failed() && signs.is_lost(Duration::ZERO));
    }
}
