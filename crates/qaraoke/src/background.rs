//! The picture that somebody chose for behind the lyrics, the break and the clock.
//!
//! The app has a copy of its own, small and dark enough. That file is the choice: without it there is no
//! picture.

mod picture;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui::{App, Context, Div, Global, ObjectFit, RenderImage, Task, div, img, prelude::*};
use image::RgbaImage;

use crate::theme;
pub use picture::Refusal;

const FILE_NAME: &str = "background.png";

/// The one that is there now is a global of GPUI, so that every screen in both windows has the same.
struct Shown(Option<Arc<RenderImage>>);

impl Global for Shown {}

/// An empty screen, with the picture on it when there is one.
pub fn behind(cx: &App) -> Div {
    let picture = shown(cx).map(|picture| {
        img(picture)
            .absolute()
            .inset_0()
            .size_full()
            .object_fit(ObjectFit::Cover)
    });
    div()
        .size_full()
        .relative()
        .bg(theme::background(cx))
        .children(picture)
}

fn shown(cx: &App) -> Option<Arc<RenderImage>> {
    cx.try_global::<Shown>()?.0.clone()
}

type Done = Result<Option<RgbaImage>, Refusal>;

/// Looks after the file. It does one thing after the other, so that the last choice wins however long the ones
/// before it take.
pub struct Background {
    file: PathBuf,
    refusal: Option<Refusal>,
    /// How many things are still to do.
    waiting: usize,
    last: Task<()>,
}

impl Background {
    /// Shows the picture from last time as soon as it is read.
    pub fn new(data_folder: &Path, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            file: data_folder.join(FILE_NAME),
            refusal: None,
            waiting: 0,
            last: Task::ready(()),
        };
        // Nobody asked for anything now. When the file is damaged, there is just no picture.
        this.queue(|file| Ok(picture::read(file).ok()), cx);
        this
    }

    /// Makes a copy of this picture and shows it.
    pub fn choose(&mut self, original: PathBuf, cx: &mut Context<Self>) {
        let copy = move |file: &Path| {
            let picture = picture::read(&original)?;
            picture::keep(&picture, file)?;
            Ok(Some(picture))
        };
        self.queue(copy, cx);
    }

    pub fn remove(&mut self, cx: &mut Context<Self>) {
        self.queue(|file| picture::remove(file).map(|()| None), cx);
    }

    fn queue(&mut self, work: impl FnOnce(&Path) -> Done + Send + 'static, cx: &mut Context<Self>) {
        let before = std::mem::replace(&mut self.last, Task::ready(()));
        let file = self.file.clone();
        self.waiting += 1;
        self.last = cx.spawn(async move |this, cx| {
            before.await;
            let done = cx.background_spawn(async move {
                let picture = work(&file)?;
                Ok(picture.map(|picture| Arc::new(picture::for_display(picture))))
            });
            let done = done.await;
            let _ = this.update(cx, |this, cx| this.finish(done, cx));
        });
        cx.notify();
    }

    fn finish(&mut self, done: Result<Option<Arc<RenderImage>>, Refusal>, cx: &mut Context<Self>) {
        self.waiting -= 1;
        self.refusal = done.as_ref().err().copied();
        if let Ok(picture) = done {
            // GPUI frees the one before when nobody has it any more.
            cx.set_global(Shown(picture));
            cx.refresh_windows();
        }
        cx.notify();
    }

    pub fn has_picture(cx: &App) -> bool {
        shown(cx).is_some()
    }

    pub fn is_busy(&self) -> bool {
        self.waiting > 0
    }

    /// Why the picture that was chosen last is not there.
    pub fn refusal(&self) -> Option<Refusal> {
        self.refusal
    }

    /// Somebody has read it.
    pub fn forget_refusal(&mut self, cx: &mut Context<Self>) {
        if self.refusal.take().is_some() {
            cx.notify();
        }
    }
}
