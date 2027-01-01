//! What is seen of all scripts together at a moment: their shapes, held back when they would flash, and the darkness behind the
//! lyrics.

use std::{sync::Arc, time::Duration};

use super::{
    guard::Guard,
    outline::Screen,
    pace::Pace,
    picture::{Lyrics, Moment, Picture, Point, Rgb},
    small::{Budget, Copies, Points, Small},
};
use crate::{
    colors::{CONTRAST, SUNG_CONTRAST},
    contrast, linear, luminance,
};

/// Left, top, right and bottom of a part of the screen, which is 100 high.
pub type Area = [f32; 4];

/// Where the texts of the app are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Words {
    pub lyrics: Option<Area>,
    /// The title, or something that the app says.
    pub top: Option<Area>,
}

impl Words {
    fn areas(&self) -> [Option<Area>; 2] {
        [self.lyrics, self.top]
    }
}

/// The picture of a script, and the images of its package.
#[derive(Clone)]
pub struct Layer {
    /// The same one for the same script.
    pub owner: usize,
    pub picture: Arc<Picture>,
    pub images: Arc<[Copies]>,
    /// This one says where the lyrics are.
    pub has_lyrics: bool,
}

/// What the scripts want to show now.
#[derive(Clone)]
pub struct Wanted {
    /// From the lowest to the highest.
    pub layers: Vec<Layer>,
    pub moment: Moment,
    /// The song goes on, so frames come one after the other.
    pub is_moving: bool,
    pub screen: Screen,
    /// The colour of what is below all of them.
    pub below: Rgb,
}

/// What is there.
pub struct Shown {
    pub layers: Vec<Layer>,
    /// For each layer the numbers of the shapes that are drawn, among those that its picture has at this moment.
    pub drawn: Vec<Vec<usize>>,
    pub moment: Moment,
    pub lyrics: Lyrics,
    small: Small,
    /// Where it is dark behind the texts of the app, the lyrics first, and how dark, from 0 to 1.
    pub shaded: [(Option<Area>, f32); 2],
    /// Something else is wanted, and has to wait for a moment.
    pub is_held: bool,
}

/// Follows what is seen.
pub struct Look {
    points: Points,
    guard: Guard,
    pace: Pace,
    /// What the last frame took of the usual budget.
    used: f32,
    shown: Shown,
}

impl Look {
    /// The guard looks at other points for each `seed`. In the app that is another one at each start.
    pub fn new(seed: u64) -> Self {
        let points = Points::new(seed);
        let small = Small::new([0.; 3], Screen::new(1., 1.), points.clone());
        Self {
            points,
            guard: Guard::default(),
            pace: Pace::default(),
            used: 0.,
            shown: Shown {
                layers: Vec::new(),
                drawn: Vec::new(),
                moment: Moment::default(),
                lyrics: Lyrics::default(),
                small,
                shaded: Default::default(),
                is_held: false,
            },
        }
    }

    /// `words` says where the texts of the app are when a script puts the lyrics there. `bearable` is the light that they bear
    /// behind them. `now` is real time.
    pub fn follow(
        &mut self,
        wanted: Wanted,
        mut words: impl FnMut(&Lyrics) -> Words,
        bearable: f32,
        now: Duration,
    ) -> &Shown {
        let mut small = Small::new(wanted.below, wanted.screen, self.points.clone());
        let mut drawn = Vec::with_capacity(wanted.layers.len());
        let room = self.pace.follow(now, wanted.is_moving, self.used);
        let mut budget = Budget::new(room);
        for (number, layer) in wanted.layers.iter().enumerate() {
            let shapes = layer.picture.at(wanted.moment);
            let coming = wanted.layers.len() - number;
            drawn.push(small.put_on(&shapes, &layer.images, &mut budget, coming));
        }
        let owner = wanted.layers.iter().find(|layer| layer.has_lyrics);
        let lyrics = owner.map_or_else(Lyrics::default, |layer| layer.picture.lyrics);
        if drawn.iter().all(Vec::is_empty) {
            // Drawing the darkness takes long on a slow computer, and there is nothing below it.
            self.shown.shaded = Default::default();
        }
        let shaded = self.shown.shaded_for(words(&lyrics), &small, bearable);
        let dark = shaded.iter().filter(|(_, shade)| *shade > 0.);
        let dark = dark
            .filter_map(|(area, _)| *area)
            .map(|area| small.part(area));
        // The dark places take time to draw too, and only the scripts need them.
        self.used = budget.used(room) + Budget::part(dark.sum());
        if self.guard.allows(&small.seen(&shaded), small.inks(), now) {
            self.shown = Shown {
                layers: wanted.layers,
                drawn,
                moment: wanted.moment,
                lyrics,
                small,
                shaded,
                is_held: false,
            };
        } else {
            self.shown.is_held = true;
            // The next line can be longer than the one before.
            let words = words(&self.shown.lyrics);
            self.shown.shaded = self.shown.shaded_for(words, &self.shown.small, bearable);
        }
        &self.shown
    }

    pub fn shown(&self) -> &Shown {
        &self.shown
    }

    /// Nothing is behind the lyrics yet.
    pub fn begin_song(&mut self) {
        self.shown.shaded = Default::default();
    }
}

impl Shown {
    /// Each point of the small picture, with the colour that is there without any text. For tests of what draws the shapes.
    pub fn points(&self) -> Vec<(Point, Rgb)> {
        self.small.points()
    }

    /// How dark it has to be behind these texts. As long as one of them is there it only gets darker, because the way back
    /// would be seen.
    fn shaded_for(&self, words: Words, small: &Small, bearable: f32) -> [(Option<Area>, f32); 2] {
        let areas = words.areas();
        std::array::from_fn(|text| match areas[text] {
            Some(area) => {
                let needed = shade(small.brightest(area), bearable);
                (Some(area), needed.max(self.shaded[text].1))
            }
            None => (None, 0.),
        })
    }
}

/// How dark a black layer has to be, so that no more light than `limit` is left.
pub(super) fn shade(bright: f32, limit: f32) -> f32 {
    if bright <= limit {
        return 0.;
    }
    1. - (limit / bright).max(0.).powf(1. / GAMMA)
}

/// A channel with a part of its value gives less than that part of its light, by about 2.2. In the dark it is less.
const GAMMA: f32 = 1.8;

/// The colours of the sung and the other part of the current line. Those of a script are taken when they can be read on what
/// the app lets be behind them, and told apart. `usual` has the ones of the app.
pub fn colors(lyrics: &Lyrics, usual: [[f32; 3]; 2], bearable: f32) -> [[f32; 3]; 2] {
    let is_readable = |color: &[f32; 3]| {
        let light = luminance(color.map(linear));
        (light + 0.05) / (bearable + 0.05) >= CONTRAST
    };
    let wanted = [
        lyrics.sung.filter(is_readable).unwrap_or(usual[0]),
        lyrics.rest.filter(is_readable).unwrap_or(usual[1]),
    ];
    let apart = contrast(wanted[0], wanted[1]);
    if apart.max(1. / apart) >= SUNG_CONTRAST {
        wanted
    } else {
        usual
    }
}
