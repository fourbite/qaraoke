//! What is behind the lyrics, the break and the clock: nothing, a picture that somebody chose, or one that moves
//! with the instruments.
//!
//! The app has a copy of the chosen picture, small and dark enough. Without that file there is no picture. It stays
//! while the moving one is on.

mod moving;
mod picture;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use async_channel::Sender;
use gpui::{App, Context, Div, Global, ObjectFit, RenderImage, Task, div, img, prelude::*};
use image::RgbaImage;
use qaraoke_engine::Strengths;

use crate::{ending, theme};
use moving::{Levels, Motion};
pub use picture::Refusal;

const FILE_NAME: &str = "background.png";

/// The one that is there now is a global of GPUI, so that every screen in both windows has the same.
#[derive(Default)]
struct Shown {
    picture: Option<Arc<RenderImage>>,
    /// The picture that moves with the instruments is on, in the place of the other one.
    moves: bool,
    /// The one of a look, on top of both. They stay as somebody chose them.
    look: Option<Arc<RenderImage>>,
    /// Here and not in the stage, which is made again with each song and could flash once more then.
    motion: Motion,
}

impl Global for Shown {}

/// An empty screen, with the picture on it when there is one. The moving one is at rest.
pub fn behind(cx: &App) -> Div {
    screen(moving::REST, cx)
}

/// The same while a song is on. `strengths` says how strong the instruments are, and is only asked when that is
/// seen.
pub fn behind_song(strengths: impl FnOnce(&mut App) -> Strengths, cx: &mut App) -> Div {
    if !is_moving_seen(cx) || cx.reduce_motion() {
        return behind(cx);
    }
    let strengths = strengths(cx);
    let now = cx.background_executor().now();
    let motion = &mut cx.default_global::<Shown>().motion;
    let levels = motion.follow(strengths, now);
    screen(levels, cx)
}

/// Whether [`behind_song`] has a picture.
pub fn has_picture_behind(cx: &App) -> bool {
    is_moving_seen(cx) || look_picture(cx).or_else(|| own_picture(cx)).is_some()
}

/// An empty screen without any picture.
pub fn plain(cx: &App) -> Div {
    div().size_full().relative().bg(theme::background(cx))
}

fn screen(levels: Levels, cx: &App) -> Div {
    let moving = is_moving_seen(cx).then(|| moving::picture(levels, theme::colors(cx)));
    let picture = look_picture(cx).or_else(|| own_picture(cx));
    let darkness = gpui::black().opacity(theme::veil(cx));
    let veil = (picture.is_some()).then(|| div().absolute().inset_0().bg(darkness));
    let picture = picture.map(|picture| {
        img(picture)
            .absolute()
            .inset_0()
            .size_full()
            .object_fit(ObjectFit::Cover)
    });
    plain(cx).children(picture).children(veil).children(moving)
}

fn look_picture(cx: &App) -> Option<Arc<RenderImage>> {
    cx.try_global::<Shown>()?.look.clone()
}

fn is_moving_seen(cx: &App) -> bool {
    Background::moves(cx) && look_picture(cx).is_none()
}

/// Shows the picture of a look on top of the one that somebody chose, or takes it away.
pub fn show_look(picture: Option<Arc<RenderImage>>, cx: &mut App) {
    cx.default_global::<Shown>().look = picture;
    cx.refresh_windows();
}

/// Makes the picture of a look ready. It has the kinds, the limits and the dimming of one's own.
pub fn read_look(picture: &[u8]) -> Result<Arc<RenderImage>, Refusal> {
    picture::read_bytes(picture).map(|it| Arc::new(picture::for_display(it)))
}

/// A picture that is shown as it is, and the pixels that it may have at most.
pub fn read_plain(picture: &[u8], most_pixels: u64) -> Result<RgbaImage, Refusal> {
    picture::read_plain(picture, most_pixels)
}

pub fn for_display(picture: RgbaImage) -> Arc<RenderImage> {
    Arc::new(picture::for_display(picture))
}

fn own_picture(cx: &App) -> Option<Arc<RenderImage>> {
    let shown = cx.try_global::<Shown>()?;
    shown.picture.clone().filter(|_| !shown.moves)
}

type Work = Box<dyn FnOnce(&Path) -> Result<Option<RgbaImage>, Refusal> + Send>;
type Done = Result<Option<Arc<RenderImage>>, Refusal>;

/// Looks after the file. One worker does one thing after the other, so that the last choice wins however long
/// the ones before it take.
pub struct Background {
    work: Sender<(Work, bool)>,
    refusal: Option<Refusal>,
    /// How many things are still to do.
    waiting: usize,
    /// Nobody chose the moving picture after the last picture.
    wants_picture: bool,
    _news: Task<()>,
}

impl Background {
    /// Shows the picture from last time as soon as it is read.
    pub fn new(data_folder: &Path, cx: &mut Context<Self>) -> Self {
        let file = data_folder.join(FILE_NAME);
        let (work, to_do) = async_channel::unbounded::<(Work, bool)>();
        let (done, news) = async_channel::unbounded();
        let worker = cx.background_spawn(async move {
            while let Ok((work, is_chosen)) = to_do.recv().await {
                let picture = work(&file);
                let picture =
                    picture.map(|it| it.map(|picture| Arc::new(picture::for_display(picture))));
                // Nobody has to be there to see it.
                let _ = done.try_send((picture, is_chosen));
            }
        });
        // The window and all that belongs to it may be gone before the app ends, and what was chosen is still
        // to be done then.
        let no_more = work.clone();
        let finish = async move {
            no_more.close();
            worker.await;
        };
        ending::wait_for(finish, cx).detach();
        let mut this = Self {
            work,
            refusal: None,
            waiting: 0,
            wants_picture: false,
            _news: cx.spawn(async move |this, cx| {
                while let Ok((done, is_chosen)) = news.recv().await {
                    let _ = this.update(cx, |this, cx| this.finish(done, is_chosen, cx));
                }
            }),
        };
        // Nobody asked for anything now. When the file is damaged, there is just no picture.
        this.queue(|file| Ok(picture::read(file).ok()), false, cx);
        this
    }

    /// Makes a copy of this picture and shows it.
    pub fn choose(&mut self, original: PathBuf, cx: &mut Context<Self>) {
        let copy = move |file: &Path| {
            let picture = picture::read(&original)?;
            picture::keep(&picture, file)?;
            Ok(Some(picture))
        };
        self.wants_picture = true;
        self.queue(copy, true, cx);
    }

    pub fn remove(&mut self, cx: &mut Context<Self>) {
        self.queue(|file| picture::remove(file).map(|()| None), false, cx);
    }

    /// Turns the picture that moves with the instruments on, or off again.
    pub fn set_moving(&mut self, moves: bool, cx: &mut Context<Self>) {
        self.wants_picture = false;
        cx.default_global::<Shown>().moves = moves;
        cx.refresh_windows();
        cx.notify();
    }

    /// Whether the moving picture is still wanted the next time. Not once a picture was chosen, because the app may
    /// end before that one is ready.
    pub fn keeps_moving(&self, cx: &App) -> bool {
        Self::moves(cx) && !(self.wants_picture && self.is_busy())
    }

    /// `is_chosen` is for a picture that takes the place of the moving one.
    fn queue(
        &mut self,
        work: impl FnOnce(&Path) -> Result<Option<RgbaImage>, Refusal> + Send + 'static,
        is_chosen: bool,
        cx: &mut Context<Self>,
    ) {
        self.waiting += 1;
        // It is closed only when the app ends.
        let _ = self.work.try_send((Box::new(work), is_chosen));
        cx.notify();
    }

    fn finish(&mut self, done: Done, is_chosen: bool, cx: &mut Context<Self>) {
        self.waiting -= 1;
        self.refusal = done.as_ref().err().copied();
        if let Ok(picture) = done {
            // GPUI frees the one before when nobody has it any more.
            let shown = cx.default_global::<Shown>();
            shown.picture = picture;
            shown.moves &= !(is_chosen && self.wants_picture);
            cx.refresh_windows();
        }
        cx.notify();
    }

    /// Whether a picture is chosen, which a look can be on top of.
    pub fn has_picture(cx: &App) -> bool {
        own_picture(cx).is_some()
    }

    /// Whether the picture is the one that moves with the instruments.
    pub fn moves(cx: &App) -> bool {
        cx.try_global::<Shown>().is_some_and(|shown| shown.moves)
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
