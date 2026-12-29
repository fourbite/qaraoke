//! How much memory a plugin can take when it is added. docs/plugins.md has the numbers, and this prints them:
//!
//! `cargo test --release -p qaraoke-plugins --test adding -- --nocapture`

use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::Instant,
};

use qaraoke_plugins::{Plugin, Refusal};

const MB: usize = 1024 * 1024;
const ABOUT: &[u8] =
    br#"{"api":1,"name":"Worst","version":"1","by":"Us","page":"","opens":["worst"],"with":[]}"#;
/// The worst file took 175 MB when this was written.
const MOST_MEMORY: usize = 192 * MB;

struct Counted;

static NOW: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: the system does all of it. This only counts.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = NOW.fetch_add(layout.size(), Relaxed) + layout.size();
        MOST.fetch_max(now, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, place: *mut u8, layout: Layout) {
        NOW.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(place, layout) }
    }
}

#[global_allocator]
static COUNTED: Counted = Counted;

/// What a plugin has besides what every plugin needs.
#[derive(Default)]
struct More {
    types: Vec<Vec<u8>>,
    functions: Vec<Vec<u8>>,
    exports: Vec<Vec<u8>>,
    elements: Vec<Vec<u8>>,
    data: usize,
}

/// A length as WebAssembly writes it: 7 bits in each byte, the lowest first.
fn number(mut value: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    while value > 0x7f {
        bytes.push(value as u8 | 0x80);
        value >>= 7;
    }
    bytes.push(value as u8);
    bytes
}

fn counted(bytes: &[u8]) -> Vec<u8> {
    [&number(bytes.len())[..], bytes].concat()
}

fn list(items: &[Vec<u8>]) -> Vec<u8> {
    [number(items.len()), items.concat()].concat()
}

/// Gives the file, and how much of it counts as code.
fn file(more: &More) -> (Vec<u8>, usize) {
    // Nothing to nothing, a number to a number, and what reads a song.
    let mut types = vec![
        b"\x60\0\0".to_vec(),
        b"\x60\x01\x7f\x01\x7f".to_vec(),
        b"\x60\x02\x7f\x7f\x01\x7e".to_vec(),
    ];
    types.extend_from_slice(&more.types);
    let mut kinds = vec![vec![1], vec![2]];
    kinds.resize(2 + more.functions.len(), vec![0]);
    let mut exports: Vec<_> = [
        ("memory", b"\x02\0"),
        ("qaraoke_space", b"\0\0"),
        ("qaraoke_read", b"\0\x01"),
    ]
    .map(|(name, what)| [&counted(name.as_bytes())[..], what].concat())
    .into();
    exports.extend_from_slice(&more.exports);
    let mut functions = vec![counted(b"\0\x41\0\x0b"), counted(b"\0\x42\0\x0b")];
    functions.extend(more.functions.iter().map(|body| counted(body)));
    let mut sections = vec![
        (1, list(&types)),
        (3, list(&kinds)),
        (4, b"\x01\x70\0\x01".to_vec()),
        // 64 MB.
        (5, b"\x01\0\x80\x08".to_vec()),
        (7, list(&exports)),
    ];
    if !more.elements.is_empty() {
        // One list that nobody uses, of texts that each give a function.
        sections.push((9, [&b"\x01\x05\x70"[..], &list(&more.elements)].concat()));
    }
    sections.push((10, list(&functions)));
    let code = sections.iter().map(|(_, content)| content.len()).sum();
    sections.push((
        11,
        [&b"\x01\0\x41\0\x0b"[..], &counted(&vec![1; more.data])].concat(),
    ));
    sections.push((0, [&counted(b"qaraoke")[..], ABOUT].concat()));
    let sections = sections
        .iter()
        .map(|(kind, content)| [&[*kind][..], &counted(content)].concat());
    let file = [b"\0asm\x01\0\0\0".to_vec()].into_iter().chain(sections);
    (file.collect::<Vec<_>>().concat(), code)
}

fn functions(functions: Vec<Vec<u8>>) -> More {
    More {
        functions,
        ..More::default()
    }
}

/// A function that opens as many blocks inside each other as fit.
fn nested(open: &[u8]) -> More {
    let count = (MB - 200) / (open.len() + 1);
    functions(vec![
        [&[0][..], &open.repeat(count), &vec![0x0b; count + 1]].concat(),
    ])
}

/// A function with four numbers that does the same again and again.
fn repeated(start: &[u8], again: &[u8], end: &[u8]) -> More {
    let count = (MB - 200) / again.len();
    let locals = b"\x01\x04\x7f";
    functions(vec![[locals, start, &again.repeat(count), end].concat()])
}

/// Each took the most memory of its kind among about 200 files that were tried.
fn worst() -> Vec<(&'static str, More)> {
    let name = |n: usize| [n, n / 64, n / 4096, n / 262_144].map(|n| b'0' + (n % 64) as u8);
    let export = |n| [&[4][..], &name(n), b"\0\0"].concat();
    vec![
        ("loops inside loops", nested(b"\x03\x40")),
        ("blocks inside blocks", nested(b"\x02\x40")),
        ("conditions inside conditions", nested(b"\x41\0\x04\x40")),
        (
            "branches with a value",
            repeated(b"\x02\x7f\x20\0", b"\x20\x01\x0d\0", b"\x0b\x1a\x0b"),
        ),
        (
            "conditions with two sides",
            repeated(b"", b"\x20\0\x04\x40\x05\x0b", b"\x0b"),
        ),
        ("calls", repeated(b"", b"\x10\x02", b"\x0b")),
        (
            "kinds of functions",
            More {
                types: vec![b"\x60\0\0".to_vec(); (MB - 200) / 3],
                ..More::default()
            },
        ),
        (
            "exports",
            More {
                exports: (0..(MB - 200) / 7).map(export).collect(),
                ..More::default()
            },
        ),
        (
            "a list of functions",
            More {
                elements: vec![b"\xd2\0\x0b".to_vec(); (MB - 200) / 3],
                ..More::default()
            },
        ),
        (
            "many locals",
            // 30,000 in each.
            functions(vec![
                [&b"\x01\xb0\xea\x01\x7f"[..], &[1; 40], b"\x0b"]
                    .concat();
                9_990
            ]),
        ),
    ]
}

/// One test, because all of them share the count.
#[test]
fn what_is_added_has_a_limit_on_its_memory() {
    println!("{:30} {:>6} {:>10} {:>10}", "", "File", "Memory", "Time");
    for (name, mut more) in worst() {
        more.data = 14 * MB;
        let (file, code) = file(&more);
        assert!(code <= MB, "{name} has {code} bytes of code");
        let before = NOW.load(Relaxed);
        MOST.store(before, Relaxed);
        let start = Instant::now();
        let plugin = Plugin::new(&file);
        let took = start.elapsed();
        let most = MOST.load(Relaxed) - before;
        let stays = NOW.load(Relaxed) - before;
        println!(
            "{name:30} {:3} MB {:7} MB {:>10} {} MB stay",
            file.len() / MB,
            most / MB,
            format!("{took:.0?}"),
            stays / MB
        );
        // Otherwise it was refused before anything was translated, and says nothing.
        assert_eq!(plugin.err(), None, "{name}");
        assert!(most <= MOST_MEMORY, "{name} took {most} bytes");
    }

    // Values that every branch copies. With 32 of them, this took 447 MB for each 1.6 MB.
    let copies = [
        // One number of its own.
        &b"\x01\x01\x7f"[..],
        &b"\x20\0".repeat(32),
        b"\x02\x03",
        &b"\x20\0\x0d\0".repeat(MB / 5),
        b"\x0b\x0f\x0b",
    ];
    let copies = More {
        types: vec![[&b"\x60\x20"[..], &[0x7f; 32], b"\x20", &[0x7f; 32]].concat()],
        functions: vec![copies.concat()],
        ..More::default()
    };
    let refusal = Plugin::new(&file(&copies).0).err();
    assert_eq!(refusal, Some(Refusal::Unsupported));

    // A place for the data that takes all of the file to work out.
    let sum = [
        &b"\x01\0\x41\0"[..],
        &b"\x41\0\x6a".repeat(4 * MB),
        b"\x0b\0",
    ]
    .concat();
    let (mut long, _) = file(&More::default());
    let section = [&[11][..], &counted(&sum)].concat();
    let empty_data = [&[11][..], &counted(b"\x01\0\x41\0\x0b\0")].concat();
    let at = long
        .windows(empty_data.len())
        .position(|w| w == empty_data)
        .unwrap();
    long.splice(at..at + empty_data.len(), section);
    let before = NOW.load(Relaxed);
    MOST.store(before, Relaxed);
    assert_eq!(Plugin::new(&long).err(), Some(Refusal::Unsupported));
    assert!(MOST.load(Relaxed) - before <= MOST_MEMORY);

    // The limit is exact.
    let nops = |count| file(&repeated_nops(count));
    let (_, code) = nops(MB - 1000);
    let fitting = MB - 1000 + MB - code;
    assert_eq!(nops(fitting).1, MB);
    assert_eq!(Plugin::new(&nops(fitting).0).err(), None);
    let more = Plugin::new(&nops(fitting + 1).0);
    assert_eq!(more.err(), Some(Refusal::TooMuchCode));
}

fn repeated_nops(count: usize) -> More {
    functions(vec![[&[0][..], &vec![1; count], b"\x0b"].concat()])
}
