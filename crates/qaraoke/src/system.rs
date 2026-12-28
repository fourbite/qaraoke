//! What the app asks of the computer it runs on, apart from sound. The tests have a computer of their own.

use std::{any::Any, rc::Rc};

use jiff::ZonedDateTime;

use crate::{
    countdown::system_clock,
    language::Language,
    log::{self, Event},
};

pub struct System {
    /// The one the system shows its own texts in.
    pub language: Language,
    /// The time in the time zone of the computer, if that is known.
    pub clock: Rc<dyn Fn() -> Option<ZonedDateTime>>,
    /// Whether the user asked the system for less motion.
    pub reduces_motion: fn() -> bool,
    /// The display does not go to sleep until what this gives is dropped.
    pub keep_display_on: Rc<dyn Fn() -> Box<dyn Any>>,
    /// Writes to the log.
    pub log: Rc<dyn Fn(Event)>,
}

/// The computer the app runs on.
impl Default for System {
    fn default() -> Self {
        Self {
            language: native::language(),
            clock: Rc::new(system_clock),
            reduces_motion: native::reduces_motion,
            keep_display_on: Rc::new(|| Box::new(native::DisplayOn::new())),
            log: Rc::new(log::write),
        }
    }
}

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
    use objc2::{rc::Retained, runtime::ProtocolObject};
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{
        NSActivityOptions, NSLocale, NSObjectProtocol, NSProcessInfo, NSString,
    };

    use crate::language::Language;

    /// The first in the list of the user. The locale would be the one of the bundle.
    pub fn language() -> Language {
        let tags = NSLocale::preferredLanguages().to_vec();
        let first = tags.first();
        first.map_or_else(Language::default, |tag| {
            Language::from_tag(&tag.to_string())
        })
    }

    pub fn reduces_motion() -> bool {
        NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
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

    use windows::{
        UI::ViewManagement::UISettings,
        Wdk::System::SystemServices::RtlGetVersion,
        Win32::{
            Globalization::GetUserDefaultUILanguage,
            System::{
                Power::{
                    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
                },
                SystemInformation::OSVERSIONINFOW,
            },
            UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_CHAR, MapVirtualKeyW, VK_OEM_COMMA},
        },
    };

    use crate::language::Language;

    /// The one of the display, and not of the region, which many people in Thailand have in English.
    pub fn language() -> Language {
        // SAFETY: it takes nothing and gives a number.
        Language::from_windows(unsafe { GetUserDefaultUILanguage() })
    }

    pub fn reduces_motion() -> bool {
        let animates = UISettings::new().and_then(|settings| settings.AnimationsEnabled());
        !animates.unwrap_or(true)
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

/// Qaraoke has no release for other systems. It builds there, for its tests.
#[cfg(not(any(target_os = "macos", windows)))]
mod native {
    use crate::language::Language;

    pub fn language() -> Language {
        Language::default()
    }

    pub fn reduces_motion() -> bool {
        false
    }

    pub fn is_comma(_: &str) -> bool {
        false
    }

    pub fn version() -> &'static str {
        "of unknown version"
    }

    pub struct DisplayOn;

    impl DisplayOn {
        pub fn new() -> Self {
            Self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(target_os = "macos", windows))]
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
