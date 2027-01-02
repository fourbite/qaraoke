//! What an answer may say, and where its shapes are at a moment.

use serde_json::{Value, json};

use super::*;
use crate::random_tests::run;

pub fn read(answer: &Value) -> Result<Picture, String> {
    let read = Picture::read(answer, &Picture::default(), &["cat.png".to_owned()], false);
    read.map_err(|wrong| wrong.text)
}

/// A picture with these shapes in one part.
pub fn shapes(shapes: Value) -> Picture {
    read(&json!({"parts": [{"name": "a", "shapes": shapes}]})).unwrap()
}

fn error(answer: Value) -> String {
    read(&answer).expect_err(&answer.to_string())
}

fn error_of_shapes(shapes: Value) -> String {
    error(json!({"parts": [{"name": "a", "shapes": shapes}]}))
}

#[test]
fn a_picture_with_something_wrong_is_not_taken() {
    for (wrong, reason) in [
        (json!([]), "not an object"),
        (json!("text"), "not an object"),
        (json!({"parts": {}}), "not a list"),
        (json!({"parts": [1]}), "a part is not an object"),
        (json!({"parts": [{"shapes": []}]}), "no name"),
        (
            json!({"parts": [{"name": "a\nb", "shapes": []}]}),
            "one line",
        ),
        (json!({"parts": [{"name": "a"}]}), "no part a from before"),
        (
            json!({"parts": [{"name": "a", "shapes": []}, {"name": "a", "shapes": []}]}),
            "two parts are called a",
        ),
        (json!({"lyrics": 1}), "not an object"),
        (json!({"lyrics": {"y": null}}), "y is not a number"),
        (json!({"lyrics": {"size": "1"}}), "size is not a number"),
        (json!({"lyrics": {"sung": "red"}}), "a color"),
        (json!({"lyrics": {"rest": 7}}), "a color"),
    ] {
        let error = error(wrong);
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn a_shape_with_something_wrong_is_not_taken() {
    let circle = |field: &str, value: Value| {
        let mut shape = json!({"circle": [1, 2, 3]});
        shape[field] = value;
        shape
    };
    for (wrong, reason) in [
        (json!({}), "not a list"),
        (json!([1]), "a shape is not an object"),
        (json!([{}]), "one of rect, circle"),
        (
            json!([{"circle": [1, 2, 3], "rect": [1, 2, 3, 4]}]),
            "one of",
        ),
        (json!([{"rect": [1, 2, 3]}]), "4 numbers"),
        (json!([{"circle": [1, 2, null]}]), "3 numbers"),
        (json!([{"path": 1}]), "not a list"),
        (json!([{"path": [[1, 2], [3, 4]]}]), "3 to 100 points"),
        (json!([{"path": vec![[1, 2]; 101]}]), "3 to 100 points"),
        (
            json!([{"path": [[0, 0], [10, 10], [10, 0], [0, 10]]}]),
            "cross each other",
        ),
        (json!([{"text": 1, "at": [1, 2]}]), "one line"),
        (json!([{"text": "a\nb", "at": [1, 2]}]), "one line"),
        (json!([{"text": "a".repeat(101), "at": [1, 2]}]), "one line"),
        (json!([{"text": "a"}]), "no place"),
        (
            json!([{"image": "../cat.png", "at": [1, 2, 3, 4]}]),
            "no picture",
        ),
        (json!([{"image": "cat.png"}]), "no place"),
        (json!([circle("color", json!("red"))]), "a color"),
        (json!([circle("color", json!("#ก12"))]), "a color"),
        (json!([circle("color", json!("#+12345"))]), "a color"),
        (json!([circle("alpha", json!("1"))]), "alpha"),
        (json!([circle("move", json!(1))]), "not an object"),
        (json!([circle("move", json!({"over": null}))]), "over"),
        (json!([circle("move", json!({"by": [1]}))]), "2 numbers"),
        (json!([circle("move", json!({"grow": "2"}))]), "grow"),
        (json!([circle("move", json!({"turn": [1]}))]), "turn"),
        (json!([circle("move", json!({"from": true}))]), "from"),
        (json!([circle("move", json!({"again": 3}))]), "again"),
    ] {
        let error = error_of_shapes(wrong);
        assert!(error.contains(reason), "{error}");
    }
}

/// A small mistake in reckoning does not cost the whole answer.
#[test]
fn a_number_that_goes_too_far_is_cut_to_the_limit() {
    let same = |one: Value, other: Value| {
        let [first, second] = [&one, &other].map(|shape| shapes(json!([shape])));
        assert_eq!(first, second, "{one}");
        assert_ne!(first, shapes(json!([])));
    };
    let rect = |rect: Value, round: f32| json!({"rect": rect, "round": round});
    same(
        rect(json!([1e30, -1e30, 3, 1]), 0.),
        rect(json!([10000, -10000, 3, 1]), 0.),
    );
    same(
        rect(json!([1, 2, -3, 1]), 0.),
        rect(json!([1, 2, 0, 1]), 0.),
    );
    same(
        rect(json!([1, 2, 3, -1]), 0.),
        rect(json!([1, 2, 3, 0]), 0.),
    );
    // The usual way to write a pill.
    same(
        rect(json!([1, 2, 22, 12]), 100.),
        rect(json!([1, 2, 22, 12]), 6.),
    );
    same(
        rect(json!([1, 2, 12, 22]), 100.),
        rect(json!([1, 2, 12, 22]), 6.),
    );
    same(
        rect(json!([1, 2, 12, 22]), -1.),
        rect(json!([1, 2, 12, 22]), 0.),
    );
    same(json!({"circle": [1, 2, -1]}), json!({"circle": [1, 2, 0]}));
    let text = |size: f32| json!({"text": "a", "at": [1, 2], "size": size});
    same(text(21.), text(20.));
    same(text(0.5), text(1.));
    let with = |field: &str, value: f64| {
        let mut shape = json!({"circle": [1, 2, 3], "move": {}});
        if field == "alpha" {
            shape[field] = json!(value);
        } else {
            shape["move"][field] = json!(value);
        }
        shape
    };
    for (field, too_little, least, most, too_much) in [
        ("alpha", -1., 0., 1., 2.),
        ("grow", -1., 0., 20., 21.),
        ("turn", -1e9, -10_000., 10_000., 1e9),
        ("over", 1., 50., 1e7, 1e8),
        ("from", -1e9, -1e8, 1e8, 1e9),
    ] {
        same(with(field, too_little), with(field, least));
        same(with(field, too_much), with(field, most));
    }
    let lyrics = |y: f32, size: f32| read(&json!({"lyrics": {"y": y, "size": size}})).unwrap();
    assert_eq!(lyrics(15., 0.1), lyrics(30., 0.5));
    assert_eq!(lyrics(99., 2.), lyrics(85., 1.));
}

#[test]
fn a_movement_can_begin_before_the_song() {
    let moves = json!({"by": [10, 0], "from": -500, "over": 1000});
    let picture = shapes(json!([{"circle": [0, 0, 1], "move": moves}]));
    assert_eq!(picture.at(at(0))[0].place.by[0], 5.);
}

#[test]
fn the_lyrics_can_stay_where_they_are() {
    let answer = json!({"lyrics": {"y": 40}, "parts": [{"name": "a", "shapes": []}]});
    let read = |stay| Picture::read(&answer, &Picture::default(), &[], stay).unwrap();
    assert_eq!(read(false).lyrics.y, 40.);
    assert_eq!(read(true).lyrics, Lyrics::default());
    assert_eq!(read(true).parts.len(), 1);
}

#[test]
fn the_sides_of_a_path_may_touch() {
    // A ring that goes in and out on the same line, a corner on another side, and two triangles that meet in a point.
    for path in [
        json!([
            [0, 0],
            [9, 0],
            [9, 9],
            [0, 9],
            [0, 0],
            [3, 3],
            [6, 3],
            [6, 6],
            [3, 6],
            [3, 3]
        ]),
        json!([[0, 0], [10, 0], [5, 5], [0, 5], [5, 0]]),
        json!([[0, 0], [10, 0], [5, 5], [10, 10], [0, 10], [5, 5]]),
        json!([[1, 1], [1, 1], [1, 1]]),
    ] {
        let mut points = path.as_array().unwrap().clone();
        // Wherever it begins, in both directions, and upside down.
        for turn in 0..4 {
            if turn == 2 {
                points = points
                    .iter()
                    .map(|it| json!([it[0], -it[1].as_f64().unwrap()]))
                    .collect();
            }
            for _ in 0..points.len() {
                points.rotate_left(1);
                assert!(!shapes(json!([{"path": points}])).parts.is_empty());
            }
            points.reverse();
        }
    }
}

#[test]
fn each_limit_is_for_the_whole_picture() {
    let circles = |count: usize| json!(vec![json!({"circle": [1, 2, 3]}); count]);
    let paths = |count: usize| json!(vec![json!({"path": vec![[1, 2]; 100]}); count]);
    let texts = |count: usize| {
        json!(vec![
            json!({"text": "ก".repeat(100), "at": [1, 2]});
            count
        ])
    };
    let two = |one: Value, other: Value| {
        read(&json!({"parts": [{"name": "a", "shapes": one}, {"name": "b", "shapes": other}]}))
    };
    let part = |name: usize| json!({"name": name.to_string(), "shapes": []});
    let parts = |count| read(&json!({"parts": (0..count).map(part).collect::<Vec<_>>()}));
    assert!(parts(16).is_ok());
    assert!(parts(17).unwrap_err().contains("16 parts"));
    for (one, most, reason) in [
        (&circles as &dyn Fn(usize) -> Value, 500, "500 shapes"),
        (&paths, 50, "5000 points"),
        (&texts, 20, "2000 letters"),
    ] {
        assert!(two(one(most), one(0)).is_ok(), "{reason}");
        assert!(two(one(most - 1), one(1)).is_ok(), "{reason}");
        let error = two(one(most - 1), one(2)).unwrap_err();
        assert!(error.contains(reason), "{error}");
        assert!(two(one(most + 1), one(0)).unwrap_err().contains(reason));
    }
    // What is in a group counts too.
    let inside = json!([{"group": circles(499)}]);
    assert!(two(inside.clone(), circles(0)).is_ok());
    assert!(two(inside, circles(1)).is_err());
    let deep = |count| (0..count).fold(json!({"group": []}), |it, _| json!({"group": [it]}));
    assert!(two(json!([deep(3)]), circles(0)).is_ok());
    let error = two(json!([deep(4)]), circles(0)).unwrap_err();
    assert!(error.contains("4 deep"), "{error}");
}

#[test]
fn an_answer_can_be_read_without_a_script() {
    let source = source("");
    let cat =
        json!({"parts": [{"name": "a", "shapes": [{"image": "cat.png", "at": [1, 2, 3, 4]}]}]});
    assert_eq!(source.read(&cat).unwrap().parts.len(), 1);
    assert_eq!(source.read(&json!([])), None);
}

#[test]
fn what_an_answer_leaves_out_stays() {
    let after =
        |before: &Picture, answer: Value| Picture::read(&answer, before, &[], false).unwrap();
    let shape = json!([{"circle": [1, 2, 3]}]);
    let first = after(
        &Picture::default(),
        json!({
            "lyrics": {"y": 30},
            "parts": [{"name": "a", "shapes": shape}, {"name": "b", "shapes": shape}],
        }),
    );
    let same = after(&first, json!({}));
    assert_eq!(same, first);
    let other = after(
        &first,
        json!({"parts": [{"name": "b"}, {"name": "c", "shapes": []}]}),
    );
    assert_eq!(other.lyrics.y, 30.);
    assert!(Arc::ptr_eq(&other.parts[0], &first.parts[1]));
    assert_eq!(other.parts[1].name, "c");
    assert_eq!(other.parts.len(), 2);
    let usual = after(&first, json!({"lyrics": {}}));
    assert_eq!(usual.lyrics, Lyrics::default());
    assert_eq!(usual.parts, first.parts);
}

fn at(at: u64) -> Moment {
    Moment {
        at: ms(at),
        is_still: false,
    }
}

fn still(at: u64) -> Moment {
    Moment {
        at: ms(at),
        is_still: true,
    }
}

#[test]
fn a_movement_counts_from_a_place_in_the_song() {
    let place = |again: Value, moment: Moment| {
        let shape = json!({
            "circle": [0, 0, 1], "alpha": 0.5,
            "move": {"by": [10, 0], "from": 1000, "over": 1000, "alpha": 0.5, "again": again},
        });
        let picture = shapes(json!([{"group": [shape], "alpha": 0.5}]));
        let shape = picture.at(moment)[0];
        (shape.place.by[0], shape.alpha)
    };
    let (once, always, back) = (json!(false), json!(true), json!("back"));
    assert_eq!(place(once.clone(), at(0)), (0., 0.25));
    assert_eq!(place(once.clone(), at(1500)), (5., 0.1875));
    assert_eq!(place(once.clone(), at(9000)), (10., 0.125));
    assert_eq!(place(always.clone(), at(2500)), (5., 0.1875));
    assert_eq!(place(always.clone(), at(3000)), (0., 0.25));
    assert_eq!(place(back.clone(), at(2000)), (10., 0.125));
    assert_eq!(place(back.clone(), at(2500)), (5., 0.1875));
    // With less motion it is where it goes, and never on its way.
    for moment in [1001, 1500, 9000, 9500] {
        assert_eq!(place(once.clone(), still(moment)), (10., 0.125));
        assert_eq!(place(always.clone(), still(moment)), (10., 0.125));
        assert_eq!(place(back.clone(), still(moment)), (0., 0.25));
    }
    assert_eq!(place(once, still(500)), (0., 0.25));
}

#[track_caller]
fn assert_near(one: Point, other: Point) {
    let far = (one[0] - other[0]).abs().max((one[1] - other[1]).abs());
    assert!(far < 1e-3, "{one:?} {other:?}");
}

#[test]
fn a_shape_turns_and_grows_around_its_middle() {
    let moves = json!({"turn": 90, "grow": 2, "by": [5, 3], "over": 1000});
    let points = |shapes: Value, moment| match pictures_outline(&self::shapes(shapes), moment) {
        Outline::Path(points) => points,
        other => panic!("{other:?}"),
    };
    // Its middle is at 20, 30. The corner at the top left goes to the top right, twice as far away.
    let rect = json!([{"rect": [10, 20, 20, 20], "move": moves}]);
    assert_near(points(rect.clone(), at(1000))[0], [45., 13.]);
    // A path with the same corners does the same.
    let path = json!([{"path": [[10, 20], [30, 20], [30, 40], [10, 40]], "move": moves}]);
    let (one, other) = (points(rect, at(300)), points(path.clone(), at(300)));
    for (one, other) in one.into_iter().zip(other) {
        assert_near(one, other);
    }
    assert_near(points(path, at(0))[2], [30., 40.]);
    // A group has the middle of all that is in it, and its own movement comes after the one inside.
    let group = json!([{
        "group": [
            {"path": [[0, 0], [2, 0], [2, 2]], "move": {"by": [1, 0], "over": 50}},
            {"rect": [8, 8, 2, 2]},
        ],
        "move": {"turn": 180, "over": 1000},
    }]);
    assert_near(points(group, at(1000))[0], [9., 10.]);
}

pub fn upright(area: [f32; 4]) -> Outline {
    Outline::Rect { area, round: 0. }
}

fn pictures_outline(picture: &Picture, moment: Moment) -> Outline {
    picture.at(moment)[0]
        .outline(&super::drawing::SCREEN)
        .unwrap()
}

#[test]
fn a_text_and_an_image_stay_upright_and_go_round_with_their_group() {
    let turns = json!({"turn": 180, "grow": 0.5, "over": 1000});
    let picture = shapes(json!([{
        "group": [
            {"image": "cat.png", "at": [0, 0, 10, 20]},
            {"text": "ab", "at": [40, 50], "size": 10},
            {"circle": [100, 100, 0]},
        ],
        "move": turns,
    }]));
    let outlines: Vec<_> = picture
        .at(at(1000))
        .iter()
        .filter_map(|shape| shape.outline(&super::drawing::SCREEN))
        .collect();
    // The middle of the group is 50, 50.
    assert_eq!(outlines[0], upright([70., 65., 75., 75.]));
    let [left, top, right, bottom] = outlines[1].bounds();
    assert_near([(left + right) / 2., (top + bottom) / 2.], [55., 50.]);
    assert!((bottom - top - 7.5).abs() < 1e-3);
}

#[test]
fn what_cannot_be_seen_is_left_out_and_the_others_keep_their_numbers() {
    let picture = shapes(json!([
        {"circle": [0, 0, 1], "alpha": 0},
        {"group": [{"circle": [0, 0, 1]}, {"circle": [0, 0, 2]}]},
        {"circle": [0, 0, 1], "move": {"grow": 0, "over": 50}},
        {"circle": [0, 0, 3]},
    ]));
    let numbers = |at_ms| -> Vec<_> { picture.at(at(at_ms)).iter().map(|it| it.number).collect() };
    assert_eq!(numbers(0), [2, 3, 4, 5]);
    assert_eq!(numbers(50), [2, 3, 5]);
}

/// Something that could be an answer, with numbers from everywhere.
pub fn random_answer(random: &mut fastrand::Rng) -> Value {
    let parts: Vec<_> = (0..random.usize(..5))
        .map(|name| {
            let count = random.usize(..8);
            json!({"name": name.to_string(), "shapes": random_shapes(random, count)})
        })
        .collect();
    let mut answer = json!({"parts": parts});
    if random.bool() {
        answer["lyrics"] = json!({"y": random.i32(10..90), "size": random.f64() * 1.2});
    }
    answer
}

fn random_number(random: &mut fastrand::Rng) -> Value {
    match random.u8(..30) {
        0 => Value::Null,
        1 => json!(1e300),
        2 => json!(-1e-300),
        3..=5 => json!(random.f64() * 20_000. - 10_000.),
        _ => json!(random.f64() * 200. - 20.),
    }
}

fn random_shapes(random: &mut fastrand::Rng, count: usize) -> Value {
    let shapes = (0..count).map(|_| {
        let mut place = |count: usize| -> Vec<Value> {
            (0..count).map(|_| random_number(random)).collect()
        };
        let (area, point, circle) = (place(4), place(2), place(3));
        let path: Vec<_> = (0..random.usize(2..12))
            .map(|_| [random_number(random), random_number(random)])
            .collect();
        let mut shape = match random.u8(..7) {
            0 => json!({"rect": area, "round": random.u8(..30)}),
            1 => json!({"circle": circle}),
            2 | 3 => json!({"path": path}),
            4 => json!({"text": "คำ ab", "at": point, "size": random.u8(..22)}),
            5 => json!({"image": "cat.png", "at": area}),
            _ => json!({"group": random_shapes(random, count / 2)}),
        };
        shape["alpha"] = json!(random.f64());
        shape["color"] = json!(format!("#{:06x}", random.u32(..0x100_0000)));
        if random.bool() {
            let again = [json!(true), json!(false), json!("back")];
            shape["move"] = json!({
                "by": [random_number(random), random_number(random)],
                "turn": random_number(random), "grow": random.f64() * 21., "alpha": random.f64(),
                "over": random.u32(40..5000), "from": random.u32(..5000), "again": again[random.usize(..3)],
            });
        }
        shape
    });
    shapes.collect::<Vec<_>>().into()
}

#[test]
fn random_pictures_never_panic() {
    let (cases, good) = run(|mut random| {
        let answer = random_answer(&mut random);
        let Ok(picture) = read(&answer) else {
            return false;
        };
        let image: Vec<u8> = vec![255, 255, 255, 255, 9, 9, 9, 99];
        let image = ImagePixels::new(2, Arc::new(image)).unwrap();
        let images = [Copies::new(vec![image]).unwrap()];
        for moment in [at(0), at(1234), still(4999)] {
            let shapes = picture.at(moment);
            let mut small = super::drawing::empty([0.1; 3]);
            let drawn = small.put_on(&shapes, &images, &mut small::Budget::new(1.), 1);
            assert!(drawn.is_sorted() && drawn.iter().all(|number| *number < shapes.len()));
            for signals in small.seen(&[]).iter().flat_map(|seen| &seen.ways) {
                assert!(
                    signals.iter().all(|it| (0.0..=1.).contains(it)),
                    "{signals:?}"
                );
            }
        }
        true
    });
    assert!(good > cases / 20, "only {good} pictures in {cases} cases");
}

#[test]
fn each_form_knows_its_bounds() {
    let picture = shapes(json!([
        {"rect": [10, 20, 30, 40]},
        {"circle": [50, 60, 7]},
        {"text": "a", "at": [3, 4]},
        {"path": [[5, 9], [8, 2], [6, 4]]},
        {"image": "cat.png", "at": [1, 2, 3, 4]},
        {"group": [{"circle": [50, 60, 7]}, {"rect": [10, 20, 30, 45]}]},
        {"group": []},
    ]));
    let forms = picture.parts[0].shapes.iter();
    let bounds: Vec<_> = forms.map(|shape| picture::bounds(&shape.form)).collect();
    let expected = [
        [10., 20., 40., 60.],
        [43., 53., 57., 67.],
        [3., 4., 3., 4.],
        [5., 2., 8., 9.],
        [1., 2., 4., 6.],
        [10., 20., 57., 67.],
        [0.; 4],
    ];
    assert_eq!(bounds, expected);
}

#[test]
fn paths_that_cross_themselves_are_found_anywhere() {
    let is_taken = |points: &[[f32; 2]]| {
        read(&json!({"parts": [{"name": "a", "shapes": [{"path": points}]}]})).is_ok()
    };
    let crossed = [[0., 0.], [10., 7.], [10., 0.], [0., 7.]];
    let hollow = [[0., 0.], [9., 1.], [4., 3.], [10., 8.], [1., 9.], [3., 4.]];
    for by in [[0., 0.], [3., 40.], [-70., 5.], [100., 90.], [-20., -30.]] {
        for turns in 0..4 {
            let moved = |points: &[[f32; 2]]| {
                let turned = points.iter().map(|[x, y]| match turns {
                    0 => [*x, *y],
                    1 => [-y, *x],
                    2 => [-x, -y],
                    _ => [*y, -x],
                });
                let moved = turned.map(|[x, y]| [x + by[0], y + by[1]]);
                moved.collect::<Vec<_>>()
            };
            assert!(!is_taken(&moved(&crossed)), "{by:?} {turns}");
            assert!(is_taken(&moved(&hollow)), "{by:?} {turns}");
        }
    }
    // The last side goes back to the first point.
    assert!(!is_taken(&[[0., 0.], [10., 0.], [10., 10.], [5., -5.]]));
}

#[test]
fn groups_in_groups_grow_twenty_times_and_no_more() {
    let grown = |depth: usize| {
        let circle = json!({"circle": [50, 50, 0.1]});
        let all = (0..depth).fold(
            circle,
            |inside, _| json!({"group": [inside], "move": {"grow": 5, "over": 50}}),
        );
        shapes(json!([all])).at(at(50))[0].place
    };
    assert_eq!(
        [1, 2, 3, 4].map(|depth| grown(depth).scale),
        [5., 20., 20., 20.]
    );
    // It is still around the same middle.
    assert_near(grown(4).of([50., 50.]), [50., 50.]);
}
