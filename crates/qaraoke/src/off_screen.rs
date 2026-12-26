//! Lets tests draw without a window on the screen, one test at a time.

use std::{
    ops::{Deref, DerefMut},
    sync::{Mutex, MutexGuard, PoisonError},
};

use gpui::TestAppContext;

static TURN: Mutex<()> = Mutex::new(());

/// An app that draws off screen. The next one waits until this one is dropped.
///
/// Decision 8 in docs/decisions.md says why: on Windows, a renderer that closes while another
/// thread opens one can crash the process.
pub struct OffScreenApp {
    // Fields drop in this order, so the renderer is gone before the next test has its turn.
    cx: TestAppContext,
    _turn: MutexGuard<'static, ()>,
}

impl OffScreenApp {
    pub fn new() -> Self {
        // A test that failed on its turn says nothing about the next one.
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let cx = TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .with_renderer_factory(gpui_platform::current_headless_renderer)
            .build();
        Self { cx, _turn: turn }
    }
}

impl Deref for OffScreenApp {
    type Target = TestAppContext;

    fn deref(&self) -> &TestAppContext {
        &self.cx
    }
}

impl DerefMut for OffScreenApp {
    fn deref_mut(&mut self) -> &mut TestAppContext {
        &mut self.cx
    }
}

#[test]
fn an_open_app_keeps_the_turn() {
    let _app = OffScreenApp::new();
    assert!(TURN.try_lock().is_err());
}
