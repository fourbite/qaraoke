//! How bright a picture of a package is, as finely as it can be seen on the screen.

use crate::{linear, luminance};

/// The most places across and down. A picture is never drawn so large that one of them is larger than a place on the screen.
const FINEST: u32 = 256;

/// The brightest light in each place, in 255ths.
#[derive(Clone, Debug)]
struct Peaks {
    /// How many of the finest places one here has across and down.
    step: usize,
    width: usize,
    cells: Vec<u8>,
}

/// The light of a picture in up to 256 x 256 places.
#[derive(Clone, Debug)]
pub struct ImageLight {
    width: usize,
    height: usize,
    /// For each corner between the places, the sum of all that is above and to the left of it: the light, and how much of what is
    /// below the picture is hidden. With these, the mean of any part is exact.
    sums: Vec<[u32; 2]>,
    /// In one size after the other, each half as large as the one before. The last one has a single place.
    peaks: Vec<Peaks>,
}

/// What a part of a picture gives, from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImageCell {
    pub mean: f32,
    pub peak: f32,
    pub alpha: f32,
}

impl ImageLight {
    /// Takes red, green, blue and alpha of each pixel, row by row. A picture has at least one.
    pub fn new(width: u32, pixels: &[[u8; 4]]) -> Self {
        let linear: [f32; 256] = std::array::from_fn(|value| linear(value as f32 / 255.));
        let height = pixels.len() as u32 / width;
        let (columns, rows) = (width.min(FINEST), height.min(FINEST));
        let mut sums = vec![[0; 2]; columns as usize + 1];
        let mut cells = Vec::with_capacity((columns * rows) as usize);
        for down in (0..rows).map(|row| range(row, rows, height)) {
            let mut row = [0; 2];
            sums.push(row);
            for across in (0..columns).map(|column| range(column, columns, width)) {
                let lines = down.clone().map(|y| &pixels[y * width as usize..]);
                let seen = lines.flat_map(|line| &line[across.clone()]);
                let [mean, peak, alpha] = mean_and_peak(seen, &linear);
                let above = sums[sums.len() - columns as usize - 1];
                row = [row[0] + u32::from(mean), row[1] + u32::from(alpha)];
                sums.push([above[0] + row[0], above[1] + row[1]]);
                cells.push(peak);
            }
        }
        let mut peaks = vec![Peaks {
            step: 1,
            width: columns as usize,
            cells,
        }];
        while let Some(smaller) = peaks.last().and_then(Peaks::half) {
            peaks.push(smaller);
        }
        Self {
            width: columns as usize,
            height: rows as usize,
            sums,
            peaks,
        }
    }

    /// The part between left, top, right and bottom, each from 0 to 1.
    pub(super) fn part(&self, [left, top, right, bottom]: [f32; 4]) -> ImageCell {
        let [left, right] = stretch(left, right, self.width);
        let [top, bottom] = stretch(top, bottom, self.height);
        let corners = [
            self.sum(right, bottom),
            self.sum(left, bottom),
            self.sum(right, top),
            self.sum(left, top),
        ];
        let all = (right - left) * (bottom - top) * 255.;
        let mean = |which: usize| {
            let [whole, beside, above, both] = corners.map(|sum| sum[which]);
            ((whole - beside - above + both) / all).clamp(0., 1.) as f32
        };
        ImageCell {
            mean: mean(0),
            peak: self.peak([left, top, right, bottom]),
            alpha: mean(1),
        }
    }

    /// The sum of all that is above and to the left of a point, which can be inside of a place.
    fn sum(&self, x: f64, y: f64) -> [f64; 2] {
        let (column, row) = (x as usize, y as usize);
        let at = |column: usize, row: usize| {
            let (column, row) = (column.min(self.width), row.min(self.height));
            self.sums[row * (self.width + 1) + column].map(f64::from)
        };
        let corners = [
            at(column, row),
            at(column + 1, row),
            at(column, row + 1),
            at(column + 1, row + 1),
        ];
        let (across, down) = (x.fract(), y.fract());
        std::array::from_fn(|which| {
            let [here, right, below, both] = corners.map(|sum| sum[which]);
            let above = here + (right - here) * across;
            above + (below + (both - below) * across - above) * down
        })
    }

    /// Rather too bright than too dark: a few places of the size that fits are enough.
    fn peak(&self, [left, top, right, bottom]: [f64; 4]) -> f32 {
        const ENOUGH: f64 = 8.;
        let longer = (right - left).max(bottom - top);
        let is_enough = |peaks: &&Peaks| longer <= ENOUGH * peaks.step as f64;
        let coarsest = &self.peaks[self.peaks.len() - 1];
        let peaks = self.peaks.iter().find(is_enough).unwrap_or(coarsest);
        let places = |from: f64, to: f64| {
            let first = from as usize / peaks.step;
            first..(to.ceil() as usize).div_ceil(peaks.step)
        };
        let rows = places(top, bottom).map(|row| &peaks.cells[row * peaks.width..]);
        let cells = rows.flat_map(|row| &row[places(left, right)]);
        f32::from(cells.copied().max().unwrap_or_default()) / 255.
    }
}

/// The pixels that a place has.
fn range(place: u32, count: u32, size: u32) -> std::ops::Range<usize> {
    let at = |place: u32| (u64::from(place) * u64::from(size) / u64::from(count)) as usize;
    at(place)..at(place + 1)
}

/// The mean light that comes from these pixels, the brightest, and their mean alpha, in 255ths.
fn mean_and_peak<'a>(pixels: impl Iterator<Item = &'a [u8; 4]>, linear: &[f32; 256]) -> [u8; 3] {
    let (mut mean, mut peak, mut alpha, mut count) = (0., 0_f32, 0., 0.);
    for [red, green, blue, seen] in pixels {
        let seen = f32::from(*seen) / 255.;
        let light = luminance([*red, *green, *blue].map(|it| linear[usize::from(it)])) * seen;
        mean += light;
        peak = peak.max(light);
        alpha += seen;
        count += 1.;
    }
    [mean / count, peak, alpha / count].map(|it| (it * 255.).round() as u8)
}

/// A stretch in places, which is inside of the picture and never empty.
fn stretch(from: f32, to: f32, count: usize) -> [f64; 2] {
    const LEAST: f64 = 1e-3;
    let count = count as f64;
    let from = (f64::from(from) * count).clamp(0., count - LEAST);
    [from, (f64::from(to) * count).clamp(from + LEAST, count)]
}

impl Peaks {
    fn half(&self) -> Option<Self> {
        if self.cells.len() == 1 {
            return None;
        }
        let height = self.cells.len() / self.width;
        let (width, rows) = (self.width.div_ceil(2), height.div_ceil(2));
        let mut cells = vec![0; width * rows];
        for (at, peak) in self.cells.iter().enumerate() {
            let cell = &mut cells[at / self.width / 2 * width + at % self.width / 2];
            *cell = (*cell).max(*peak);
        }
        Some(Self {
            step: self.step * 2,
            width,
            cells,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [u8; 4] = [255; 4];
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const CLEAR: [u8; 4] = [255, 255, 255, 0];

    fn image(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> ImageLight {
        let pixels: Vec<_> = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| pixel(x, y))
            .collect();
        ImageLight::new(width, &pixels)
    }

    fn cell(mean: f32, peak: f32, alpha: f32) -> ImageCell {
        ImageCell { mean, peak, alpha }
    }

    /// The peak can be brighter than it has to be.
    #[track_caller]
    fn assert_near(one: ImageCell, other: ImageCell) {
        let far = [one.mean - other.mean, one.alpha - other.alpha];
        let is_near = far.iter().all(|it| it.abs() < 0.02);
        assert!(is_near && one.peak >= other.peak, "{one:?} {other:?}");
    }

    const WHOLE: [f32; 4] = [0., 0., 1., 1.];

    #[test]
    fn one_pixel_is_the_whole_picture() {
        let light = image(1, 1, |_, _| WHITE);
        assert_eq!(light.part(WHOLE), cell(1., 1., 1.));
        assert_eq!(light.part([0.3, 0.3, 0.3, 0.3]), cell(1., 1., 1.));
        assert_eq!(light.part([1., 1., 1., 1.]), cell(1., 1., 1.));
    }

    #[test]
    fn each_part_has_its_own_light() {
        for (width, height) in [(64, 36), (63, 37), (2000, 3), (3, 1500)] {
            let light = image(width, height, |x, _| {
                if x * 3 < width {
                    WHITE
                } else if x * 3 < width * 2 {
                    BLACK
                } else {
                    CLEAR
                }
            });
            assert_near(light.part([0., 0., 0.3, 1.]), cell(1., 1., 1.));
            assert_near(light.part([0.4, 0.2, 0.6, 0.3]), cell(0., 0., 1.));
            assert_near(light.part([0.7, 0., 1., 1.]), cell(0., 0., 0.));
            assert_near(light.part([0., 0., 1., 1.]), cell(1. / 3., 1., 2. / 3.));
        }
    }

    #[test]
    fn a_small_bright_thing_is_never_lost() {
        let light = image(
            700,
            700,
            |x, y| if (x, y) == (350, 351) { WHITE } else { BLACK },
        );
        for size in [0.01, 0.1, 0.5] {
            let part = light.part([
                0.5 - size / 2.,
                0.5 - size / 2.,
                0.5 + size / 2.,
                0.5 + size / 2.,
            ]);
            assert_eq!(part.peak, 1., "{size}");
            assert!(part.mean < 0.1);
        }
        assert_eq!(light.part([0.8, 0.8, 1., 1.]).peak, 0.);
    }

    /// A small part is exact, and a large one takes places of a sixteenth of the picture.
    #[test]
    fn a_peak_is_looked_for_in_places_as_large_as_the_part_needs() {
        for is_turned in [false, true] {
            let light = |bright: u32| {
                let is_there = |x: u32, y: u32| if is_turned { y } else { x } == bright;
                image(256, 256, |x, y| if is_there(x, y) { WHITE } else { BLACK })
            };
            let peak = |bright: u32, from: f32, to: f32| {
                let [from, to] = [from, to].map(|at| at / 256.);
                let part = if is_turned {
                    [0., from, 1. / 256., to]
                } else {
                    [from, 0., to, 1. / 256.]
                };
                light(bright).part(part).peak
            };
            assert_eq!(peak(200, 200., 201.), 1.);
            assert_eq!(peak(200, 201., 208.), 0.);
            assert_eq!(peak(200, 193., 200.), 0.);
            // 99 of the finest places: 16 of them are one here.
            assert_eq!(peak(200, 100., 199.), 1.);
            assert_eq!(peak(215, 100., 199.), 0.);
            assert_eq!(peak(90, 100., 199.), 0.);
        }
        let light = image(256, 100, |_, _| BLACK);
        let steps: Vec<_> = light.peaks.iter().map(|peaks| peaks.step).collect();
        assert_eq!(steps, [1, 2, 4, 8, 16, 32, 64, 128, 256]);
    }

    #[test]
    fn a_pattern_is_even_from_far_away_and_seen_from_near() {
        let light = image(
            256,
            256,
            |x, y| if (x + y) % 2 == 0 { WHITE } else { BLACK },
        );
        assert_near(light.part(WHOLE), cell(0.5, 1., 1.));
        let one = 1. / 256.;
        assert_near(light.part([0., 0., one, one]), cell(1., 1., 1.));
        assert_near(light.part([one, 0., 2. * one, one]), cell(0., 0., 1.));
    }

    #[test]
    fn the_last_row_and_column_count_no_more_than_the_others() {
        for size in [257, 129, 33, 5] {
            let is_last = |x: u32, y: u32| x == size - 1 || y == size - 1;
            let light = image(size, size, |x, y| if is_last(x, y) { WHITE } else { BLACK });
            let part = (2 * size - 1) as f32 / (size * size) as f32;
            assert_near(light.part(WHOLE), cell(part, 1., 1.));
        }
    }
}
