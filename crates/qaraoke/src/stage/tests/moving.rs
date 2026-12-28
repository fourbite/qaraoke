//! The picture that moves with the instruments, behind the words.

use gpui::{AppContext, Entity};
use qaraoke_engine::Instruments;

use super::*;
use crate::{background::Background, theme::Theme};

/// The stage with the moving picture, and with strengths that the test sets.
struct Moving {
    screen: Screen,
    strengths: Rc<Cell<Strengths>>,
    background: Entity<Background>,
}

impl Moving {
    fn new(lyrics: Vec<LyricLine>) -> Self {
        let screen = Screen::new(WINDOWS[0], lyrics);
        let strengths = Rc::new(Cell::new(Strengths::default()));
        let asked = strengths.clone();
        screen
            .window
            .update(&mut screen.cx.clone(), |stage, _, _| {
                stage.strengths = Box::new(move |_| asked.get());
            })
            .unwrap();
        // Nothing is read from this folder, and nothing is written.
        let folder = std::path::Path::new("no such folder");
        let background = screen
            .cx
            .update(|cx| cx.new(|cx| Background::new(folder, cx)));
        screen.cx.run_until_parked();
        let mut this = Self {
            screen,
            strengths,
            background,
        };
        this.set_moving(true);
        this
    }

    fn set_moving(&mut self, moves: bool) {
        let background = self.background.clone();
        self.screen.cx.update(|cx| {
            background.update(cx, |background, cx| background.set_moving(moves, cx));
        });
    }

    /// The picture some time after these strengths began.
    fn picture_after(&mut self, strengths: [f32; Instruments::COUNT], millis: u64) -> Picture {
        self.strengths.set(Strengths::new(strengths));
        self.screen.picture_at(secs(20));
        let clock = Duration::from_millis(millis);
        self.screen.cx.advance_clock(clock);
        self.screen.picture_at(secs(20))
    }
}

fn light(color: [f32; 3]) -> f32 {
    theme::luminance(color.map(theme::linear))
}

fn brightest(picture: &Picture) -> f32 {
    let light =
        |pixel: &[u8; 4]| light([pixel[2], pixel[1], pixel[0]].map(|it| f32::from(it) / 255.));
    picture.pixels.iter().map(light).fold(0., f32::max)
}

/// `theme.rs` tests that every text can be read on `surface`, and on what is darker.
#[test]
fn no_pixel_behind_the_words_is_brighter_than_the_surface() {
    let mut moving = Moving::new(Vec::new());
    for theme in Theme::ALL {
        moving.screen.cx.update(|cx| theme.show(cx));
        moving.picture_after([0.; 5], 5000);
        let picture = moving.picture_after([1.; 5], 200);
        let colors = theme.colors();
        assert!(picture.has(colors.surface), "{theme:?}");
        assert!(picture.has(colors.background), "{theme:?}");
        let surface = light([colors.surface.r, colors.surface.g, colors.surface.b]);
        assert!(brightest(&picture) <= surface + 1e-4, "{theme:?}");
    }
}

#[test]
fn the_picture_moves_behind_the_words_and_never_on_top_of_them() {
    let mut moving = Moving::new(vec![line(1, "ที่นี่มีเพลง")]);
    let words = |picture: &Picture| {
        let sung = Theme::Night.colors().accent;
        let color = [sung.b, sung.g, sung.r].map(|it| (it * 255.).round() as u8);
        let is_sung = |pixel: &&[u8; 4]| pixel[..3] == color;
        picture.pixels.iter().filter(is_sung).count()
    };
    let rest = moving.picture_after([0.; 5], 5000);
    let drums = moving.picture_after([1., 0., 0., 0., 0.], 200);
    assert!(rest.pixels != drums.pixels);
    assert!(words(&rest) > 0);
    assert_eq!(words(&rest), words(&drums));
    // The drums are in the middle.
    let pixel = |picture: &Picture, x: f32| {
        let height = picture.pixels.len() / picture.width;
        picture.pixels[height * 3 / 10 * picture.width + (picture.width as f32 * x) as usize]
    };
    assert!(pixel(&rest, 0.45) != pixel(&drums, 0.45));
    assert_eq!(pixel(&rest, 0.1), pixel(&drums, 0.1));
}

#[test]
fn it_stands_still_with_less_motion_and_is_not_there_when_it_is_off() {
    let mut moving = Moving::new(Vec::new());
    moving.screen.cx.update(|cx| cx.set_reduce_motion(true));
    let rest = moving.picture_after([0.; 5], 5000);
    let loud = moving.picture_after([1.; 5], 200);
    assert!(rest.pixels == loud.pixels);
    assert!(!loud.has(Theme::Night.colors().surface));
    moving.set_moving(false);
    let off = moving.picture_after([1.; 5], 200);
    assert!(off.pixels != rest.pixels);
    let first = off.pixels[0];
    assert!(off.pixels.iter().all(|pixel| *pixel == first));
}
