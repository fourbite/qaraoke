//! Writes the list of words into `plugins/start-here`: the types for an editor, and the tables of the page for an AI helper.
//!
//! `cargo run -p qaraoke-plugins --example words`. Its test fails when one of the two is old.

use std::{fmt::Write, fs, path::PathBuf};

use qaraoke_plugins::{
    script::words::{
        ACTS, EVENTS, FOUND, Kind, LYRICS, MOVE, PART, PHONES, PICTURE, SHAPE, SHAPES, Thing,
        WAITING, Word,
    },
    words::{Field, LOOK, MANIFEST},
};

const TYPES: &str = "qaraoke.d.ts";
const PAGE: &str = "for-an-ai-helper.md";

fn main() {
    for (name, written) in [(TYPES, types()), (PAGE, page(&read(PAGE)))] {
        fs::write(file(name), written).expect("the folder is there");
    }
}

fn file(name: &str) -> PathBuf {
    let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    crates.join("../../plugins/start-here").join(name)
}

fn read(name: &str) -> String {
    let text = fs::read_to_string(file(name)).expect("it is there");
    text.replace("\r\n", "\n")
}

fn types() -> String {
    let mut all = "// What a script for Qaraoke hears and draws, for an editor. The app has no use for this file.\n\
        // It is written from the list of words that the app reads by, so change nothing here.\n"
        .to_owned();
    all += "\n/** The app calls it when something happens. Nothing, or null, changes nothing. */\n";
    all += "declare function hear(event: HearEvent): Picture | null | void;\n";
    let names = |things: &[Thing], end: &str| {
        let names = things.iter().map(|thing| capital(thing.name) + end);
        names.collect::<Vec<_>>().join(" | ")
    };
    let _ = writeln!(
        all,
        "\n/** An event of a later version can have another `what`. Leave those out. */"
    );
    let _ = writeln!(all, "type HearEvent = {};", names(EVENTS, "Event"));
    for event in EVENTS {
        let _ = writeln!(all, "\n/** {} */", event.says);
        let _ = writeln!(all, "interface {}Event {{", capital(event.name));
        let _ = writeln!(all, "    what: \"{}\";", event.name);
        event
            .words
            .iter()
            .for_each(|word| add_word(&mut all, word, true));
        all += "}\n";
    }
    for thing in [&WAITING, &FOUND, &PICTURE, &PHONES, &LYRICS, &PART, &MOVE] {
        add_type(&mut all, thing, "");
    }
    let _ = writeln!(all, "\ntype Act = {};", names(ACTS, "Act"));
    for act in ACTS {
        let _ = writeln!(all, "\n/** {} */", act.says);
        let _ = writeln!(all, "interface {}Act {{", capital(act.name));
        act.words
            .iter()
            .for_each(|word| add_word(&mut all, word, word.is_needed));
        all += "}\n";
    }
    let _ = writeln!(all, "\ntype Shape = {};", names(SHAPES, "Shape"));
    add_type(&mut all, &SHAPE, "Shape");
    for shape in SHAPES {
        let _ = writeln!(all, "\n/** {} */", shape.says);
        let _ = writeln!(all, "interface {}Shape extends EveryShape {{", shape.name);
        shape
            .words
            .iter()
            .for_each(|word| add_word(&mut all, word, word.is_needed));
        all += "}\n";
    }
    all += "\n/** Like \"#ffb224\". */\ntype Color = `#${string}`;\n";
    all
}

fn add_type(all: &mut String, thing: &Thing, end: &str) {
    let _ = writeln!(all, "\n/** {} */", thing.says);
    let _ = writeln!(all, "interface {}{end} {{", thing.name);
    thing
        .words
        .iter()
        .for_each(|word| add_word(all, word, word.is_needed));
    all.push_str("}\n");
}

fn add_word(all: &mut String, word: &Word, is_there: bool) {
    let mark = if is_there { "" } else { "?" };
    let says = match limits(word) {
        Some(limits) => format!("{} {limits}", word.says),
        None => word.says.to_owned(),
    };
    let _ = writeln!(all, "    /** {says} */");
    let _ = writeln!(all, "    {}{mark}: {};", word.name, type_of(&word.kind));
}

fn type_of(kind: &Kind) -> String {
    match kind {
        Kind::Number(_) | Kind::Told => "number".to_owned(),
        Kind::ToldOrNull => "number | null".to_owned(),
        Kind::Text => "string".to_owned(),
        Kind::OneOf(texts) => {
            let texts: Vec<_> = texts.iter().map(|text| format!("\"{text}\"")).collect();
            texts.join(" | ")
        }
        Kind::Switch => "boolean".to_owned(),
        Kind::Any => "any".to_owned(),
        Kind::Pieces => "[at: number, text: string][]".to_owned(),
        Kind::Keys => {
            "(\"F1\" | \"F2\" | \"F3\" | \"F4\" | \"F5\" | \"F6\" | \"F7\" | \"F8\")[]".to_owned()
        }
        Kind::Buttons => "string[]".to_owned(),
        Kind::Waiting => "WaitingSong[]".to_owned(),
        Kind::Found => "FoundSong[]".to_owned(),
        Kind::Acts => "Act[]".to_owned(),
        Kind::Settings => "{ [id: string]: any }".to_owned(),
        Kind::Place(numbers) => {
            let numbers: Vec<_> = numbers
                .iter()
                .map(|name| format!("{name}: number"))
                .collect();
            format!("[{}]", numbers.join(", "))
        }
        Kind::Path => "[x: number, y: number][]".to_owned(),
        Kind::Color => "Color".to_owned(),
        Kind::Again => "boolean | \"back\"".to_owned(),
        Kind::One(thing) => thing.name.to_owned(),
        Kind::Shapes => "Shape[]".to_owned(),
        Kind::Parts => "Part[]".to_owned(),
    }
}

fn limits(word: &Word) -> Option<String> {
    let Kind::Number(number) = word.kind else {
        return None;
    };
    Some(format!(
        "From {} to {}, and {} without it.",
        number.from, number.to, number.usual
    ))
}

fn capital(name: &str) -> String {
    name[..1].to_uppercase() + &name[1..]
}

/// The page with new tables between its marks. All the rest is written by hand.
fn page(page: &str) -> String {
    let mut page = page.to_owned();
    for (mark, table) in [
        ("manifest", fields(MANIFEST)),
        ("look", fields(LOOK)),
        ("events", events()),
        ("answer", answer()),
        ("acts", acts()),
    ] {
        let (start, end) = (format!("<!-- {mark} -->\n"), format!("<!-- /{mark} -->"));
        let (before, rest) = page.split_once(&start).expect("the page has the mark");
        let (_, after) = rest.split_once(&end).expect("the mark has an end");
        page = [before, &start, &table, &end, after].concat();
    }
    page
}

const fn must(is_needed: bool) -> &'static str {
    if is_needed { "yes" } else { "" }
}

fn fields(fields: &[Field]) -> String {
    let mut table = "| Field | Needed | |\n|---|---|---|\n".to_owned();
    for field in fields {
        let most = field.most.filter(|_| field.name != "id");
        let most = most.map(|most| format!(" Up to {most} characters."));
        let (name, says) = (field.name, field.says);
        let must = must(field.is_needed);
        let _ = writeln!(
            table,
            "| `{name}` | {must} | {says}{} |",
            most.unwrap_or_default()
        );
    }
    table
}

fn events() -> String {
    let mut table = "| `event.what` | | |\n|---|---|---|\n".to_owned();
    for event in EVENTS {
        let _ = writeln!(table, "| `{}` | | **{}** |", event.name, event.says);
        // The page says once what each of them has.
        let own = |word: &&Word| !matches!(word.name, "at" | "now");
        for word in event.words.iter().filter(own) {
            let _ = writeln!(table, "| | `{}` | {} |", word.name, word.says);
        }
    }
    table
}

fn acts() -> String {
    let mut table = "| In `do` | Is | |\n|---|---|---|\n".to_owned();
    for act in ACTS {
        for word in act.words {
            let kind = type_of(&word.kind);
            let _ = writeln!(table, "| `{}` | `{kind}` | {} |", word.name, word.says);
        }
    }
    table
}

fn answer() -> String {
    let mut tables = String::new();
    let all = [&PICTURE, &PHONES, &LYRICS, &PART]
        .into_iter()
        .chain(SHAPES);
    for thing in all.chain([&SHAPE, &MOVE]) {
        let title = match thing.words[0].kind {
            _ if SHAPES.iter().any(|shape| shape.name == thing.name) => {
                format!("Shape `{}`", thing.words[0].name)
            }
            _ if thing.name == SHAPE.name => "Every shape".to_owned(),
            _ => thing.name.to_owned(),
        };
        let _ = writeln!(tables, "**{title}.** {}\n", thing.says);
        tables += "| Word | Needed | Is | |\n|---|---|---|---|\n";
        for word in thing.words {
            let limits = limits(word).map(|limits| format!(" {limits}"));
            let kind = type_of(&word.kind).replace('|', "or");
            let (name, must) = (word.name, must(word.is_needed));
            let says = [word.says, &limits.unwrap_or_default()].concat();
            let _ = writeln!(tables, "| `{name}` | {must} | `{kind}` | {says} |");
        }
        tables.push('\n');
    }
    tables
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_types_and_the_page_have_the_words_of_the_app() {
        let how = "cargo run -p qaraoke-plugins --example words";
        assert!(read(TYPES) == types(), "{TYPES} is old: {how}");
        let text = read(PAGE);
        assert!(text == page(&text), "{PAGE} is old: {how}");
    }
}
