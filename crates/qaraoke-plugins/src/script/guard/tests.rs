use super::*;

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

type Frame = Vec<Seen>;

/// The same for every choice of the texts.
fn seen(signals: impl Fn(usize, usize) -> Signals) -> Frame {
    let point = |point: usize| Seen {
        ways: [signals(point % COLUMNS, point / COLUMNS); WAYS],
        inks: [None; MOST_TEXTS],
    };
    (0..POINTS).map(point).collect()
}

fn even(light: f32) -> Frame {
    seen(|_, _| [light, 0.])
}

/// A block of the screen that is bright, with its first column and row, on a dark one.
fn block([left, top]: [usize; 2], [wide, high]: [usize; 2]) -> Frame {
    seen(|column, row| {
        let is_inside = (left..left + wide).contains(&column) && (top..top + high).contains(&row);
        [f32::from(u8::from(is_inside)), 0.]
    })
}

/// When it got brighter in so many ms, while the second one is wanted in every second one of these times.
fn rises(every: u64, length: u64, dark: &Frame, bright: &Frame) -> Vec<u64> {
    let mut guard = Guard::default();
    let (mut was_bright, mut rises) = (false, Vec::new());
    for at in (0..length).step_by(10) {
        let is_bright = at / every % 2 == 1;
        if guard.allows(if is_bright { bright } else { dark }, &[], ms(at)) {
            if is_bright && !was_bright {
                rises.push(at);
            }
            was_bright = is_bright;
        }
    }
    rises
}

fn is_held(dark: &Frame, bright: &Frame) -> bool {
    rises(50, 600, dark, bright).len() < 6
}

#[test]
fn a_screen_gets_brighter_twice_in_a_second_at_most() {
    let (dark, bright) = (even(0.1), even(1.));
    assert_eq!(rises(1000, 4000, &dark, &bright).len(), 2);
    assert_eq!(rises(250, 2000, &dark, &bright), [250, 750, 1250, 1750]);
    for every in [100, 50, 30, 10] {
        let rises = rises(every, 2000, &dark, &bright);
        assert!(rises.len() >= 3, "{every}: {rises:?}");
        for pair in rises.windows(2) {
            assert!(pair[1] - pair[0] >= 500, "{every}: {pair:?}");
        }
    }
}

#[test]
fn what_nobody_notices_may_flash() {
    assert!(!is_held(&even(0.1), &even(0.14)));
    assert!(is_held(&even(0.1), &even(0.16)));
    let red = |strength| seen(move |_, _| [0.2, strength]);
    assert!(!is_held(&red(0.), &red(0.06)));
    assert!(is_held(&red(0.), &red(0.07)));
}

#[test]
fn a_quarter_of_a_block_may_flash_wherever_it_is() {
    let dark = even(0.);
    let [wide, high] = BLOCK;
    assert_eq!([wide, high], [43, 36]);
    let (last, lowest) = (COLUMNS - wide, ROWS - high);
    for corner in [[0, 0], [last, lowest], [last, 0], [0, lowest], [30, 20]] {
        // Nine rows of the block are a quarter of it.
        assert!(!is_held(&dark, &block(corner, [wide, 9])), "{corner:?}");
        assert!(is_held(&dark, &block(corner, [wide, 10])), "{corner:?}");
    }
    // Two that are farther apart than a block do not count together.
    let two = |apart: usize| {
        let there = move |column: usize, row: usize| {
            row < 7 && (column < 43 || (column >= apart && column < apart + 43))
        };
        seen(move |column, row| [f32::from(u8::from(there(column, row))), 0.])
    };
    assert!(!is_held(&dark, &two(80)));
    let below = seen(|column, row| {
        let is_there = column < 43 && (row < 7 || (20..27).contains(&row));
        [f32::from(u8::from(is_there)), 0.]
    });
    assert!(is_held(&dark, &below));
}

#[test]
fn a_block_reaches_from_edge_to_edge() {
    let together = |points: [[usize; 2]; 2]| {
        let mut there = vec![false; POINTS];
        for [column, row] in points {
            there[row * COLUMNS + column] = true;
        }
        most_in_a_block(&there)
    };
    let (right, bottom) = (COLUMNS - 1, ROWS - 1);
    // Two corners of a block that is 43 wide and 36 high, in each corner of the screen.
    for (near, far, farther) in [
        ([0, 0], [42, 35], [[43, 35], [42, 36]]),
        (
            [right, 0],
            [right - 42, 35],
            [[right - 43, 35], [right - 42, 36]],
        ),
        (
            [0, bottom],
            [42, bottom - 35],
            [[43, bottom - 35], [42, bottom - 36]],
        ),
        (
            [right, bottom],
            [right - 42, bottom - 35],
            [[right - 43, bottom - 35], [right - 42, bottom - 36]],
        ),
    ] {
        assert_eq!(together([near, far]), 2, "{near:?}");
        for farther in farther {
            assert_eq!(together([near, farther]), 1, "{near:?} {farther:?}");
        }
    }
    assert_eq!(most_in_a_block(&[true; POINTS]), 43 * 36);
}

#[test]
fn parts_that_flash_in_turn_count_together() {
    // Each of them alone would be allowed.
    let one = block([0, 0], [43, 9]);
    let other = block([0, 9], [43, 9]);
    assert!(is_held(&one, &other));
}

#[test]
fn a_point_that_flashes_with_one_choice_of_the_texts_counts() {
    for way in 0..WAYS {
        let mut bright = even(0.5);
        for seen in &mut bright {
            seen.ways[way][0] = 1.;
        }
        assert!(is_held(&even(0.5), &bright), "{way}");
    }
}

#[test]
fn a_light_that_goes_up_in_small_steps_is_one_rise() {
    let mut guard = Guard::default();
    for step in 0..100 {
        assert!(
            guard.allows(&even(step as f32 / 100.), &[], ms(step * 10)),
            "{step}"
        );
    }
}

#[test]
fn small_steps_down_and_up_add_up() {
    let mut guard = Guard::default();
    let mut held = 0;
    for step in 0..120_u64 {
        // From dark to bright and back in 200 ms, 0.04 at a time at the most.
        let part = (step % 40) as f32 / 20.;
        let light = even(0.8 * (1. - (part - 1.).abs()));
        held += usize::from(!guard.allows(&light, &[], ms(step * 5)));
    }
    assert!(held > 0);
}

/// The time in milliseconds has room for seven weeks.
#[test]
fn it_goes_on_after_seven_weeks() {
    let (dark, bright) = (even(0.), even(1.));
    let mut guard = Guard::default();
    let start = u64::from(u32::MAX) - 700;
    let allowed: Vec<_> = (0..14)
        .map(|step| {
            let seen = if step % 2 == 1 { &bright } else { &dark };
            guard.allows(seen, &[], ms(start + step * 100))
        })
        .collect();
    let count = allowed.iter().filter(|it| !**it).count();
    assert!((3..=8).contains(&count), "{allowed:?}");
}

/// How many of the frames of two seconds are held, 50 in a second.
fn held(frame: impl Fn(u64, usize, usize) -> f32) -> usize {
    let mut guard = Guard::default();
    let frames = (0..2000).step_by(20).map(|at| {
        let seen = seen(|column, row| [frame(at, column, row), 0.]);
        !guard.allows(&seen, &[], ms(at))
    });
    frames.filter(|is_held| *is_held).count()
}

/// One of four groups of columns is bright, and then none, about seven times in a second.
fn lamp(at: u64, group: usize) -> f32 {
    0.8 * f32::from(u8::from((at + group as u64 * 140) % 560 < 70))
}

#[test]
fn a_faint_flicker_does_not_hide_lamps_that_take_turns() {
    let lamps = |at: u64, column: usize, _: usize| lamp(at, column % 4);
    assert!(held(lamps) > 10);
    // A fifth of all points flash by themselves, which is allowed, and so little that it is not what is seen.
    let faint = |at: u64| 0.06 * f32::from(u8::from(at.is_multiple_of(40)));
    let is_faint = |column: usize, row: usize| (column + row * 2).is_multiple_of(5);
    let flicker = |at, column, row| if is_faint(column, row) { faint(at) } else { 0. };
    assert_eq!(held(flicker), 0);
    let both = |at, column, row| {
        if is_faint(column, row) {
            faint(at)
        } else {
            lamp(at, column % 4)
        }
    };
    let count = held(both);
    assert!(count > 10, "{count}");
}

/// What flashes by itself is counted once, and not again for the tile and the block that it is in.
#[test]
fn a_part_that_may_flash_may_do_so_in_a_tile_too() {
    let part = |at: u64, column: usize, row: usize| {
        let is_there = column.is_multiple_of(5) && row < 60;
        f32::from(u8::from(is_there && at % 80 < 40))
    };
    assert_eq!(held(part), 0);
}

/// The first tiles of a block that is five of them wide, from this corner on.
fn is_in_tiles(count: usize, [left, top]: [usize; 2], column: usize, row: usize) -> bool {
    let is_right = (left..left + 5 * TILE).contains(&column) && row >= top;
    is_right && (row - top) / TILE * 5 + (column - left) / TILE < count
}

/// They are too few to change the light of the block, so only their own light tells it.
#[test]
fn a_quarter_of_a_block_may_have_lamps_that_take_turns() {
    for corner in [[0, 0], [COLUMNS - 5 * TILE, ROWS - 2 * TILE], [40, 24]] {
        let lamps = |count: usize, faint: f32| {
            move |at: u64, column: usize, row: usize| {
                if !is_in_tiles(count, corner, column, row) {
                    0.
                } else if (column + row * 2).is_multiple_of(5) {
                    faint * f32::from(u8::from(at.is_multiple_of(40)))
                } else {
                    lamp(at, column % 4)
                }
            }
        };
        assert_eq!(held(lamps(6, 0.)), 0, "{corner:?}");
        assert!(held(lamps(7, 0.)) > 10, "{corner:?}");
        // What flashes by itself in a tile hides no more than its own light.
        assert!(held(lamps(7, 0.06)) > 10, "{corner:?}");
    }
}

#[test]
fn tiles_that_may_flash_may_do_so_in_their_block_too() {
    // Both halves together change the light of the block by more than one notices.
    let halves = |at: u64, column: usize, row: usize| {
        let is_bright = (at + column as u64 % 2 * 260) % 520 < 100;
        f32::from(u8::from(is_bright && is_in_tiles(6, [0, 0], column, row)))
    };
    assert_eq!(held(halves), 0);
}

#[test]
fn the_light_of_tiles_and_blocks_is_the_mean_of_their_points() {
    let light = |column: usize, row: usize| ((column * 37 + row * 101) % 97) as f32;
    let mut means = Means::default();
    for (spot, seen) in seen(|column, row| [light(column, row), 1.])
        .iter()
        .enumerate()
    {
        means.add(spot, &[seen.ways; 3]);
    }
    let assert_means = |ways: Vec<Way>, across: usize, [wide, high]: [usize; 2]| {
        for (number, way) in ways.iter().enumerate() {
            let [left, top] = [number % across * TILE, number / across * TILE];
            let rows = top..top + high * TILE;
            let all = rows.flat_map(|row| (left..left + wide * TILE).map(move |it| (it, row)));
            let sum: f32 = all.map(|(column, row)| light(column, row)).sum();
            let mean = sum / (wide * high * TILE * TILE) as f32;
            for [is, red] in way.as_flattened() {
                assert!((is - mean).abs() < 0.01, "{number}: {is} is not {mean}");
                assert!((red - 1.).abs() < 0.01, "{number}: {red}");
            }
        }
    };
    let (tiles, blocks) = (means.tiles(), means.blocks());
    assert_eq!([tiles.len(), blocks.len()], [16 * 9, 12 * 6]);
    assert_means(tiles, 16, [1, 1]);
    assert_means(blocks, 12, [5, 4]);
}

#[test]
fn a_rise_is_known_when_what_flashes_by_itself_is_as_bright() {
    let after = |known: f32| {
        let mut cell = Cell::new(0.2);
        for (at, value) in [(500, 0.5), (510, 0.7), (520, 0.3)] {
            cell.follow(value, 0.05, 0., at);
        }
        // From 0.2 on, although it came in two steps.
        assert!((cell.swing - 0.5).abs() < 1e-6, "{}", cell.swing);
        cell.follow(0.6, 0.05, known, 530);
        assert!((cell.swing - 0.3).abs() < 1e-6, "{}", cell.swing);
        cell.too_soon
    };
    assert_eq!([after(0.), after(0.28), after(0.3)], [530, 530, 0]);
}
