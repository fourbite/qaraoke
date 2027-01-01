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

/// How many frames of two seconds are held when these elevenths of all columns are bright, and how bright. A block of pieces has
/// four times eleven columns, wherever it is.
fn held_columns(light: f32, is_bright: impl Fn(u64, usize) -> bool) -> usize {
    held(|at, column, _| light * f32::from(u8::from(is_bright(at, column % 11))))
}

/// The mean light of a block changes by a twentieth at most here, which nobody follows.
#[test]
fn dark_lamps_that_take_turns_flash_together() {
    let in_turns = |groups: usize, wide: usize, every: u64| {
        held_columns(0.15, move |at, column| {
            (at / every) as usize % groups == column / wide
        })
    };
    assert!(in_turns(3, 3, 200) > 10);
    // A quarter of a block may do what it likes, and more of it twice in a second.
    assert_eq!(in_turns(5, 2, 200), 0);
    assert_eq!(in_turns(3, 3, 500), 0);
    let red = |every: u64| {
        let mut guard = Guard::default();
        let frames = (0..2000).step_by(20).map(|at| {
            let is_red = |column: usize| (at / every) as usize % 3 == column % 3;
            let seen = seen(|column, _| [0., 0.15 * f32::from(u8::from(is_red(column)))]);
            !guard.allows(&seen, &[], ms(at))
        });
        frames.filter(|is_held| *is_held).count()
    };
    assert!(red(200) > 10);
    assert_eq!(red(500), 0);
}

#[test]
fn a_light_that_comes_in_parts_is_one_flash() {
    // A third more each 150 ms, and all of it gets dark together, once in a second.
    let wipe = |at: u64, column: usize| at % 1000 >= 100 + column as u64 / 4 * 150;
    assert_eq!(held_columns(0.15, wipe), 0);
}

/// Which of these moments may be shown. Each has a sign for each eleventh of all columns that is bright then.
fn allowed(moments: &[(u64, &str)]) -> Vec<bool> {
    let mut guard = Guard::default();
    let each = moments.iter().map(|(at, bright)| {
        let is_bright = |column: usize| bright.as_bytes().get(column % 11) == Some(&b'#');
        let seen = seen(|column, _| [0.12 * f32::from(u8::from(is_bright(column))), 0.]);
        guard.allows(&seen, &[], ms(*at))
    });
    each.collect()
}

#[test]
fn what_gets_brighter_within_a_moment_does_so_together() {
    let second = |apart: u64| {
        allowed(&[
            (0, ""),
            (1000, "      ####"),
            (1100, ""),
            (1200, "##"),
            (1200 + apart, "####"),
        ])
    };
    assert_eq!(second(99), [true, true, true, true, false]);
    assert_eq!(second(100), [true; 5]);
}

#[test]
fn a_block_flashes_again_after_half_a_second() {
    let second = |at: u64| allowed(&[(0, ""), (1000, "#####"), (1100, ""), (at, "     ####")]);
    assert_eq!(second(1499), [true, true, true, false]);
    assert_eq!(second(1500), [true; 4]);
    // It counts from the last one that was shown.
    let third = |at: u64| {
        let moments: [(u64, &str); 6] = [
            (0, ""),
            (1000, "#####"),
            (1100, ""),
            (1500, "     ####"),
            (1600, ""),
            (at, "#####"),
        ];
        allowed(&moments)[5]
    };
    assert!(!third(1999));
    assert!(third(2000));
}

#[test]
fn it_has_to_get_dark_between_two_flashes() {
    // What got darker before the last flash is of no matter, and what did so in the same frame is.
    let dark = |at: u64| {
        let with_the_flash = [(0, ""), (100, "      ####"), (at, "#####")];
        let before = [(0, ""), (100, "      ####"), (at, ""), (1000, "#####")];
        let mut moments = if at == 1000 {
            with_the_flash.to_vec()
        } else {
            before.to_vec()
        };
        moments.push((1200, "##### ####"));
        *allowed(&moments).last().unwrap()
    };
    assert!(dark(900));
    assert!(!dark(1000));
    // One colour gets bright a moment before the other one is dark. That is no second flash.
    let fades = allowed(&[
        (0, ""),
        (100, "      ####"),
        (1000, "##### ####"),
        (1040, "#####"),
        (1080, "#####"),
    ]);
    assert_eq!(fades, [true; 5]);
}

/// So many points from the left in rows as wide as a block of pieces, from this one on. Too dark for the light of a tile.
fn first_points(sets: &[(usize, usize)]) -> Frame {
    seen(|column, row| {
        let is_in = |(top, count): &(usize, usize)| {
            row >= *top && column < 44 && (row - top) * 44 + column < *count
        };
        [0.09 * f32::from(u8::from(sets.iter().any(is_in))), 0.]
    })
}

#[test]
fn a_block_flashes_with_more_than_a_quarter_of_its_points() {
    let last = |frames: [Frame; 4]| {
        let mut guard = Guard::default();
        let allowed = frames.iter().zip([0, 1000, 1100, 1200]);
        let allowed = allowed.map(|(frame, at)| guard.allows(frame, &[], ms(at)));
        allowed.last().unwrap()
    };
    let none = || first_points(&[]);
    let two = |one: usize, other: usize| {
        last([
            none(),
            first_points(&[(0, one)]),
            none(),
            first_points(&[(18, other)]),
        ])
    };
    // A quarter of 44 x 36.
    assert!(two(396, 397));
    assert!(two(397, 396));
    assert!(!two(397, 397));
    // The same for those that get dark in between.
    let dark = |count: usize| {
        let all = first_points(&[(0, 500)]);
        let rest: Vec<_> = all
            .iter()
            .enumerate()
            .map(|(spot, point)| {
                let is_dark = spot / COLUMNS * 44 + spot % COLUMNS < count && spot % COLUMNS < 44;
                Seen {
                    ways: if is_dark { [[0.; 2]; WAYS] } else { point.ways },
                    inks: point.inks,
                }
            })
            .collect();
        let with_more: Vec<_> = rest
            .iter()
            .zip(first_points(&[(18, 450)]))
            .map(|(rest, more)| Seen {
                ways: if more.ways[0][0] > 0. {
                    more.ways
                } else {
                    rest.ways
                },
                inks: rest.inks,
            })
            .collect();
        last([none(), all, rest, with_more])
    };
    assert!(dark(396));
    assert!(!dark(397));
}

#[test]
fn a_point_is_in_the_square_around_it() {
    assert_eq!((PIECES, PLACES, MOST_TOGETHER), ([11, 9], [22, 10], 396));
    let all = |size: usize| {
        for spot in 0..POINTS {
            let square = square_of(spot, size);
            let [left, top] = [square % (COLUMNS / size), square / (COLUMNS / size)];
            let [column, row] = [spot % COLUMNS, spot / COLUMNS];
            assert!((left * size..(left + 1) * size).contains(&column), "{spot}");
            assert!((top * size..(top + 1) * size).contains(&row), "{spot}");
        }
    };
    all(PIECE);
    all(TILE);
}

#[test]
fn a_block_that_flashes_with_one_choice_of_the_texts_counts() {
    for (way, which) in (0..WAYS).flat_map(|way| [(way, 0), (way, 1)]) {
        let mut guard = Guard::default();
        let frames = (0..2000).step_by(20).map(|at| {
            let mut seen = even(0.);
            for (spot, seen) in seen.iter_mut().enumerate() {
                let is_bright = (at / 200) as usize % 3 == spot % COLUMNS % 11 / 3;
                seen.ways[way][which] = 0.15 * f32::from(u8::from(is_bright));
            }
            !guard.allows(&seen, &[], ms(at))
        });
        assert!(
            frames.filter(|is_held| *is_held).count() > 10,
            "{way} {which}"
        );
    }
}

/// What is too little at once does not begin a flash, so the next one is the first.
#[test]
fn a_quarter_or_what_comes_too_late_begins_no_flash() {
    let allowed_at_the_end = |count: usize| {
        let mut guard = Guard::default();
        let other = (18, 500);
        let frames = [
            (0, vec![]),
            (100, vec![other]),
            (1000, vec![other, (0, count)]),
            (1100, vec![(0, count)]),
            (1200, vec![other, (0, count)]),
        ];
        let each = frames.map(|(at, sets)| guard.allows(&first_points(&sets), &[], ms(at)));
        each[4]
    };
    assert!(allowed_at_the_end(396));
    assert!(!allowed_at_the_end(397));
    let second_part = |at: u64| {
        let moments = [
            (0, ""),
            (1000, "##"),
            (at, "####"),
            (1200, ""),
            (1300, "     ####"),
        ];
        allowed(&moments)[4]
    };
    assert!(!second_part(1099));
    assert!(second_part(1100));
}

/// What got brighter before it was dark belongs to the flash before.
#[test]
fn only_what_gets_brighter_after_the_dark_is_another_flash() {
    let allowed_at_the_end = |count: usize| {
        let mut guard = Guard::default();
        let early = (30, 100);
        let frames = [
            (0, vec![]),
            (1000, vec![(0, 500)]),
            (1150, vec![(0, 500), early]),
            (1160, vec![early]),
            (1200, vec![early, (18, count)]),
        ];
        let each = frames.map(|(at, sets)| guard.allows(&first_points(&sets), &[], ms(at)));
        each[4]
    };
    assert!(allowed_at_the_end(396));
    assert!(!allowed_at_the_end(397));
}

#[test]
fn a_block_of_points_is_found_wherever_it_is() {
    let (right, bottom) = (COLUMNS - 44, ROWS - 36);
    for [left, top] in [[0, 0], [right, 0], [0, bottom], [right, bottom], [40, 16]] {
        let lamps = |at: u64, column: usize, row: usize| {
            let is_in = (left..left + 44).contains(&column) && (top..top + 36).contains(&row);
            // No point gets brighter twice in half a second.
            let group = (at / 200) as usize % 3;
            0.15 * f32::from(u8::from(is_in && (column - left) % 11 / 3 == group))
        };
        assert!(held(lamps) > 10, "{left} {top}");
    }
}
