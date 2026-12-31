//! What the app asks of the computer it runs on, apart from sound. The tests have a computer of their own.

use std::{any::Any, env, ffi::OsString, path::PathBuf, rc::Rc, sync::Arc};

use gpui::{App, PlatformDisplay, Task};
use jiff::ZonedDateTime;

use crate::{
    countdown::system_clock,
    displays::About,
    language::Language,
    log::{self, Event},
    report_page::FindReport,
};

/// The answer comes later. Without one there was no log.
pub type DeleteLog = Rc<dyn Fn() -> async_channel::Receiver<bool>>;

pub struct System {
    /// The one the system shows its own texts in.
    pub language: Language,
    /// The time in the time zone of the computer, if that is known.
    pub clock: Rc<dyn Fn() -> Option<ZonedDateTime>>,
    /// Whether the user asked the system for less motion. The answer may come later, or never.
    pub reduces_motion: fn(&App) -> Task<bool>,
    /// The display does not go to sleep until what this gives is dropped.
    pub keep_display_on: Rc<dyn Fn() -> Box<dyn Any>>,
    /// What a display is called, and how to know it again.
    pub about_display: fn(&dyn PlatformDisplay) -> About,
    /// Writes to the log.
    pub log: Rc<dyn Fn(Event)>,
    /// What there is to report now.
    pub find_report: FindReport,
    /// Deletes the log, and says whether it is gone.
    pub delete_log: DeleteLog,
}

/// The computer the app runs on.
impl Default for System {
    fn default() -> Self {
        Self {
            language: native::language(),
            clock: Rc::new(system_clock),
            reduces_motion: native::reduces_motion,
            keep_display_on: Rc::new(|| Box::new(native::DisplayOn::new())),
            about_display: native::about_display,
            log: Rc::new(log::write),
            find_report: Arc::new(log::report),
            delete_log: Rc::new(log::delete),
        }
    }
}

/// For a system whose identifier belongs to the display itself.
#[cfg(not(windows))]
fn key(display: &dyn PlatformDisplay) -> String {
    let uuid = display.uuid();
    uuid.map_or_else(
        |_| u64::from(display.id()).to_string(),
        |uuid| uuid.to_string(),
    )
}

/// The version of the app.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The system with its version, and the kind of processor.
pub fn name() -> String {
    let (system, processor) = (std::env::consts::OS, std::env::consts::ARCH);
    format!("{system} {} {processor}", native::version())
}

/// Whether this is the name that GPUI gives the key of the comma. Windows names a key by its letter in the
/// layout that is in use, which is another one in Thai.
pub fn is_comma(key: &str) -> bool {
    key == "," || native::is_comma(key)
}

#[cfg(target_os = "macos")]
mod native {
    use gpui::{App, PlatformDisplay, Task};
    use objc2::{MainThreadMarker, rc::Retained, runtime::ProtocolObject};
    use objc2_app_kit::{NSScreen, NSWorkspace};
    use objc2_foundation::{
        NSActivityOptions, NSLocale, NSNumber, NSObjectProtocol, NSProcessInfo, NSString,
    };

    use crate::{displays::About, language::Language};

    pub fn about_display(display: &dyn PlatformDisplay) -> About {
        let id = u64::from(display.id());
        let screens = MainThreadMarker::new().map(NSScreen::screens);
        let mut screens = screens.iter().flat_map(|screens| screens.iter());
        let screen = screens.find(|screen| number(screen) == Some(id));
        About {
            key: super::key(display),
            name: screen.map(|screen| screen.localizedName().to_string()),
        }
    }

    /// The one that GPUI has as the id of the display.
    fn number(screen: &NSScreen) -> Option<u64> {
        let number = screen
            .deviceDescription()
            .objectForKey(&NSString::from_str("NSScreenNumber"))?;
        Some(number.downcast::<NSNumber>().ok()?.as_u32().into())
    }

    /// The first in the list of the user. The locale would be the one of the bundle.
    pub fn language() -> Language {
        let tags = NSLocale::preferredLanguages().to_vec();
        let first = tags.first();
        first.map_or_else(Language::default, |tag| {
            Language::from_tag(&tag.to_string())
        })
    }

    pub fn reduces_motion(_: &App) -> Task<bool> {
        Task::ready(NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion())
    }

    /// GPUI asks macOS for the letter that goes with Cmd, which is a comma in Thai too.
    pub fn is_comma(_: &str) -> bool {
        false
    }

    pub fn version() -> String {
        let version = NSProcessInfo::processInfo().operatingSystemVersionString();
        version.to_string()
    }

    pub struct DisplayOn(Retained<ProtocolObject<dyn NSObjectProtocol>>);

    impl DisplayOn {
        pub fn new() -> Self {
            let options =
                NSActivityOptions::UserInitiated | NSActivityOptions::IdleDisplaySleepDisabled;
            // People can read the reason in the list of `pmset -g assertions`.
            let reason = NSString::from_str("Someone sings");
            Self(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &reason))
        }
    }

    impl Drop for DisplayOn {
        fn drop(&mut self) {
            // SAFETY: it is what `beginActivityWithOptions_reason` gave.
            unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
        }
    }
}

#[cfg(windows)]
mod native {
    use std::marker::PhantomData;

    use gpui::{App, PlatformDisplay, Task};
    use windows::{
        UI::ViewManagement::UISettings,
        Wdk::System::SystemServices::RtlGetVersion,
        Win32::{
            Devices::Display::{
                DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
                DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
                DISPLAYCONFIG_TARGET_DEVICE_NAME, DisplayConfigGetDeviceInfo,
                GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
            },
            Foundation::ERROR_SUCCESS,
            Globalization::GetUserDefaultUILanguage,
            Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFOEXW},
            System::{
                Power::{
                    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
                },
                SystemInformation::OSVERSIONINFOW,
            },
            UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_CHAR, MapVirtualKeyW, VK_OEM_COMMA},
        },
    };

    use crate::{displays::About, language::Language};

    /// GPUI knows a display only by its place in the system, such as the second one, which can be another
    /// television tomorrow. The path has the model and the connector.
    pub fn about_display(display: &dyn PlatformDisplay) -> About {
        about_monitor(HMONITOR(u64::from(display.id()) as _))
    }

    pub(super) fn about_monitor(monitor: HMONITOR) -> About {
        let place = place(monitor);
        let targets = paths().into_iter().filter(|path| place_of(path) == place);
        let target = place.and_then(|_| targets.filter_map(|path| target(&path)).next());
        let key = target.map(|target| text(&target.monitorDevicePath));
        let name = target.map(|target| text(&target.monitorFriendlyDeviceName));
        let filled = |text: Option<String>| text.filter(|text| !text.is_empty());
        About {
            key: filled(key).unwrap_or_else(|| place.map(|place| text(&place)).unwrap_or_default()),
            name: filled(name),
        }
    }

    /// The text before the first zero.
    fn text(text: &[u16]) -> String {
        let end = text.iter().position(|unit| *unit == 0);
        String::from_utf16_lossy(&text[..end.unwrap_or(text.len())])
    }

    /// The name that Windows has for the place of a display, such as `\\.\DISPLAY2`.
    fn place(monitor: HMONITOR) -> Option<[u16; 32]> {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: the size says that it is the longer one of the two structs, which begins with the other.
        let is_known = unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) };
        is_known.as_bool().then_some(info.szDevice)
    }

    /// The ways from the graphics cards to the displays that are on.
    fn paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
        let flags = QDC_ONLY_ACTIVE_PATHS;
        let (mut paths, mut modes) = (0, 0);
        // SAFETY: it fills in the two numbers.
        let result = unsafe { GetDisplayConfigBufferSizes(flags, &mut paths, &mut modes) };
        if result != ERROR_SUCCESS {
            return Vec::new();
        }
        let mut all = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut all_modes = vec![Default::default(); modes as usize];
        // SAFETY: the numbers are the lengths of the two lists.
        let result = unsafe {
            QueryDisplayConfig(
                flags,
                &mut paths,
                all.as_mut_ptr(),
                &mut modes,
                all_modes.as_mut_ptr(),
                None,
            )
        };
        // A display that went between the two calls is no error worth more than a missing name.
        all.truncate(if result == ERROR_SUCCESS {
            paths as usize
        } else {
            0
        });
        all
    }

    fn place_of(path: &DISPLAYCONFIG_PATH_INFO) -> Option<[u16; 32]> {
        let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            },
            ..Default::default()
        };
        // SAFETY: the header is the start of the struct that it has the kind and the size of.
        let result = unsafe { DisplayConfigGetDeviceInfo((&raw mut source).cast()) };
        (result == 0).then_some(source.viewGdiDeviceName)
    }

    fn target(path: &DISPLAYCONFIG_PATH_INFO) -> Option<DISPLAYCONFIG_TARGET_DEVICE_NAME> {
        let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                adapterId: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            },
            ..Default::default()
        };
        // SAFETY: as above.
        let result = unsafe { DisplayConfigGetDeviceInfo((&raw mut target).cast()) };
        (result == 0).then_some(target)
    }

    /// The one of the display, and not of the region, which many people in Thailand have in English.
    pub fn language() -> Language {
        // SAFETY: it takes nothing and gives a number.
        Language::from_windows(unsafe { GetUserDefaultUILanguage() })
    }

    pub fn reduces_motion(_: &App) -> Task<bool> {
        let animates = UISettings::new().and_then(|settings| settings.AnimationsEnabled());
        Task::ready(!animates.unwrap_or(true))
    }

    pub fn is_comma(key: &str) -> bool {
        // SAFETY: it only looks up a number.
        let letter = unsafe { MapVirtualKeyW(u32::from(VK_OEM_COMMA.0), MAPVK_VK_TO_CHAR) };
        char::from_u32(letter).is_some_and(|letter| key.chars().eq([letter]))
    }

    /// The one that other calls give depends on what the app says it was made for.
    pub fn version() -> String {
        let mut version = OSVERSIONINFOW {
            dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        // SAFETY: it fills in the struct, whose size it is told.
        let _ = unsafe { RtlGetVersion(&mut version) };
        let (major, minor) = (version.dwMajorVersion, version.dwMinorVersion);
        format!("{major}.{minor}.{}", version.dwBuildNumber)
    }

    /// Windows keeps this for each thread, so it must end on the one it began on.
    pub struct DisplayOn(PhantomData<*const ()>);

    impl DisplayOn {
        pub fn new() -> Self {
            // SAFETY: it only sets flags of this thread.
            unsafe {
                SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)
            };
            Self(PhantomData)
        }
    }

    impl Drop for DisplayOn {
        fn drop(&mut self) {
            // SAFETY: as above.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
#[path = "system/linux.rs"]
mod native;

/// A folder that people on Linux can move with a variable, as `XDG_DATA_HOME` does with `.local/share`.
pub fn xdg_folder(variable: &str, in_home: &str) -> Option<PathBuf> {
    xdg_folder_from(env::var_os(variable), env::home_dir(), in_home)
}

/// Only a whole path counts. Another one would lead somewhere else from each folder the app is started in.
fn xdg_folder_from(
    moved: Option<OsString>,
    home: Option<PathBuf>,
    in_home: &str,
) -> Option<PathBuf> {
    let moved = moved.map(PathBuf::from).filter(|path| path.is_absolute());
    moved.or_else(|| Some(home?.join(in_home)))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn a_folder_is_in_the_home_unless_somebody_moved_it() {
        let home = env::temp_dir();
        let moved = home.join("moved");
        let folder = |variable: Option<&Path>| {
            let variable = variable.map(|path| path.as_os_str().to_owned());
            xdg_folder_from(variable, Some(home.clone()), ".cache").unwrap()
        };
        assert_eq!(folder(Some(&moved)), moved);
        for nothing in [None, Some(Path::new("")), Some(Path::new("moved"))] {
            assert_eq!(folder(nothing), home.join(".cache"));
        }
        assert_eq!(xdg_folder_from(None, None, ".cache"), None);
        assert_eq!(
            xdg_folder_from(Some(moved.clone().into()), None, ""),
            Some(moved)
        );
    }

    #[test]
    fn the_name_of_the_system_has_its_version() {
        let name = name();
        let version = name.strip_prefix(std::env::consts::OS);
        let version = version.and_then(|name| name.strip_suffix(std::env::consts::ARCH));
        // Every system that the app runs on has a version of at least 10.
        let numbers = version.unwrap().split(|c: char| !c.is_ascii_digit());
        let first = numbers
            .filter_map(|number| number.parse::<u32>().ok())
            .next();
        assert!(first >= Some(10), "{name}");
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn the_language_is_the_one_of_the_system() {
        let (program, args): (_, &[&str]) = if cfg!(windows) {
            (
                "powershell",
                &["-NoProfile", "-Command", "(Get-UICulture).Name"],
            )
        } else {
            ("defaults", &["read", "-g", "AppleLanguages"])
        };
        let said = std::process::Command::new(program).args(args).output();
        let said = String::from_utf8_lossy(&said.unwrap().stdout).into_owned();
        // macOS gives a list, with the first one in front.
        let mut tags = said.split(|c: char| !c.is_ascii_alphanumeric() && c != '-');
        let first = tags.find(|tag| !tag.is_empty()).unwrap_or_default();
        assert_eq!(
            System::default().language,
            Language::from_tag(first),
            "{said}"
        );
    }

    #[test]
    fn a_comma_is_a_comma_and_no_letter_is() {
        assert!(is_comma(","));
        assert!(!is_comma("a") && !is_comma("space") && !is_comma(""));
    }

    /// Windows keeps the layout for each thread, so the other tests do not notice.
    #[cfg(windows)]
    #[test]
    fn the_key_of_the_comma_is_known_in_a_thai_layout() {
        use windows::{
            Win32::UI::Input::KeyboardAndMouse::{
                ACTIVATE_KEYBOARD_LAYOUT_FLAGS, ActivateKeyboardLayout, LoadKeyboardLayoutW,
            },
            core::w,
        };
        let none = ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0);
        // SAFETY: the name is a text that ends with a zero.
        unsafe {
            let thai = LoadKeyboardLayoutW(w!("0000041E"), none).unwrap();
            ActivateKeyboardLayout(thai, none).unwrap();
        }
        assert!(is_comma("ม"));
        assert!(is_comma(","));
        assert!(!is_comma("ใ"));
    }

    #[cfg(windows)]
    #[test]
    fn windows_says_which_display_it_is() {
        use windows::Win32::{
            Foundation::POINT,
            Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint},
        };
        // SAFETY: it takes a place and gives the display that has it.
        let first = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let about = native::about_monitor(first);
        // Both the path of a monitor and the name of its place start like this.
        assert!(about.key.starts_with(r"\\"), "{about:?}");
        assert_ne!(about.name.as_deref(), Some(""));
        assert_eq!(about, native::about_monitor(first));

        let none = native::about_monitor(HMONITOR::default());
        assert_eq!((none.key.as_str(), none.name), ("", None));
    }

    /// Whether the system says that this process keeps the display on.
    #[cfg(target_os = "macos")]
    fn is_display_kept_on() -> bool {
        let said = std::process::Command::new("pmset")
            .args(["-g", "assertions"])
            .output()
            .unwrap();
        let ours = format!("pid {}(", std::process::id());
        let said = String::from_utf8_lossy(&said.stdout).into_owned();
        said.lines()
            .any(|line| line.contains(&ours) && line.contains("PreventUserIdleDisplaySleep"))
    }

    /// Whether this thread kept the display on. Asking ends it.
    #[cfg(windows)]
    fn is_display_kept_on() -> bool {
        use windows::Win32::System::Power::{
            ES_CONTINUOUS, ES_DISPLAY_REQUIRED, SetThreadExecutionState,
        };
        // SAFETY: it only sets flags of this thread.
        let before = unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        before.contains(ES_DISPLAY_REQUIRED)
    }

    #[cfg(any(target_os = "macos", windows))]
    #[test]
    fn the_display_is_kept_on_until_that_is_dropped() {
        let keep_display_on = System::default().keep_display_on;
        assert!(!is_display_kept_on());
        let kept = keep_display_on();
        assert!(is_display_kept_on());
        drop(kept);
        let kept = keep_display_on();
        drop(kept);
        assert!(!is_display_kept_on());
    }
}
