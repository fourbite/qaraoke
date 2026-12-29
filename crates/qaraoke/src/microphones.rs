//! What the app asks of the microphones of the computer. The tests have some that are made up.

use async_channel::Receiver;
use qaraoke_engine::{Heard, Input, InputError, SoundDevice, input_devices};

/// Whether the user lets the app listen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Given,
    /// Nobody was asked yet.
    Open,
    Refused,
}

/// A microphone that is open. Dropping it closes it.
pub trait Listener: Send {
    /// It hears nothing before this.
    fn start(&self) -> Result<(), InputError>;
    fn is_lost(&self) -> bool;
}

impl Listener for Input {
    // untested: only a real microphone starts
    fn start(&self) -> Result<(), InputError> {
        Input::start(self)
    }

    // untested: only a real microphone goes away
    fn is_lost(&self) -> bool {
        Input::is_lost(self)
    }
}

/// Opening and listing can take a while, so nobody does that on the interface thread.
pub trait Microphones: Send + Sync {
    /// The ones that are connected now. This asks nobody for anything.
    fn list(&self) -> Vec<SoundDevice>;
    fn permission(&self) -> Permission;
    /// Lets the system ask the user, once. The answer comes later.
    fn ask(&self) -> Receiver<bool>;
    /// Opens the one with this id, or none.
    fn open(&self, id: &str) -> Result<(Box<dyn Listener>, Heard), InputError>;
}

/// The microphones of the computer the app runs on.
pub struct SystemMicrophones;

impl Microphones for SystemMicrophones {
    // untested: the computers of the tests may have none
    fn list(&self) -> Vec<SoundDevice> {
        input_devices()
    }

    fn permission(&self) -> Permission {
        native::permission()
    }

    // untested: it would ask whoever runs the tests
    fn ask(&self) -> Receiver<bool> {
        native::ask()
    }

    fn open(&self, id: &str) -> Result<(Box<dyn Listener>, Heard), InputError> {
        let (input, heard) = Input::open(id)?;
        // untested: only a real microphone opens
        Ok((Box::new(input), heard))
    }
}

#[cfg(target_os = "macos")]
mod native {
    use async_channel::Receiver;
    use block2::RcBlock;
    use objc2::{class, msg_send, runtime::Bool};
    use objc2_foundation::NSString;

    use super::Permission;

    // The class is only there with the framework.
    #[link(name = "AVFoundation", kind = "framework")]
    unsafe extern "C" {
        static AVMediaTypeAudio: &'static NSString;
    }

    /// The values of `AVAuthorizationStatus`. The ones that are left are "restricted" and "denied".
    const NOT_DETERMINED: isize = 0;
    const AUTHORIZED: isize = 3;

    pub fn permission() -> Permission {
        // SAFETY: the method takes a media type and gives an `NSInteger`.
        let status: isize = unsafe {
            msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: AVMediaTypeAudio]
        };
        match status {
            AUTHORIZED => Permission::Given,
            NOT_DETERMINED => Permission::Open,
            _ => Permission::Refused,
        }
    }

    pub fn ask() -> Receiver<bool> {
        let (answer, answered) = async_channel::bounded(1);
        // The system calls it on a thread of its own.
        let handler = RcBlock::new(move |is_given: Bool| {
            let _ = answer.try_send(is_given.as_bool());
        });
        // SAFETY: the method takes a media type and a block with one `BOOL`, and copies the block.
        let () = unsafe {
            msg_send![
                class!(AVCaptureDevice),
                requestAccessForMediaType: AVMediaTypeAudio,
                completionHandler: &*handler,
            ]
        };
        answered
    }
}

/// Windows asks nobody about an app like this one. Whoever turned the microphones off for all of them is
/// told when one is opened.
#[cfg(not(target_os = "macos"))]
mod native {
    use async_channel::Receiver;

    use super::Permission;

    pub fn permission() -> Permission {
        Permission::Given
    }

    // untested: with the permission there is nothing to ask
    pub fn ask() -> Receiver<bool> {
        async_channel::bounded(1).1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It only reads what the user said before, so it asks nobody.
    #[test]
    fn the_system_says_whether_the_app_may_listen() {
        let permission = SystemMicrophones.permission();
        println!("{permission:?}");
        if cfg!(not(target_os = "macos")) {
            assert_eq!(permission, Permission::Given);
        }
        // Reading it is no question.
        assert_eq!(SystemMicrophones.permission(), permission);
    }

    #[test]
    fn a_microphone_that_is_not_there_does_not_open() {
        let opened = SystemMicrophones.open("nobody");
        assert!(matches!(opened, Err(InputError::Away)));
        assert!(SystemMicrophones.list().iter().all(|it| !it.id.is_empty()));
    }
}
