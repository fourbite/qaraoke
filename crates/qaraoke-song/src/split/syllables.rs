//! Finds the syllables in Thai, which has no space between words and no sign between syllables.
//!
//! Every way to cut the text into written syllables has a cost, and the cheapest one wins. The words of a
//! dictionary are a hint: a syllable that reaches over the edge of one costs more. So a name or slang that
//! the dictionary does not know is still cut into whole syllables.

/// How a syllable is written. `K` is the consonant or two that it starts with, `T` a tone mark if there is
/// one, `F` the consonant that ends it, and `f` the same if there is one. The rest is as it is.
#[rustfmt::skip]
const SHAPES: &[&str] = &[
    "KTะ", "KัTF", "KัTวะ", "KTาf", "KTำ", "KิTf", "KีTf", "KึTf", "KืTF", "KืTอ", "KุTf", "KูTf",
    "KTอf", "K็อF", "K็", "KTวF", "KรรF", "KรรTf", "Kฤf", "ฤf", "ๆ",
    "เKTf", "เK็F", "เKTะ", "เKTา", "เKTาะ", "เKTอf", "เKTอะ", "เKิTF", "เKีTยf", "เKีTยะ", "เKืTอf",
    "เKืTอะ", "แKTf", "แK็F", "แKTะ", "โKTf", "โKTะ", "ใKT", "ไKT", "ไKTย",
];
/// A syllable without a written vowel, such as คน.
const NO_VOWEL: &str = "KTF";

/// Two consonants that a syllable starts with.
const PAIRS: &[&str] = &[
    "กร", "กล", "กว", "ขร", "ขล", "ขว", "คร", "คล", "คว", "ตร", "ปร", "ปล", "ผล", "พร", "พล", "ทร",
    "สร", "ศร", "บร", "บล", "ดร", "ฟร", "ฟล", "หง", "หญ", "หน", "หม", "หย", "หร", "หล", "หว",
];
/// Two consonants that a syllable ends with. Only the first is sung.
const LAST_PAIRS: &[&str] = &["ทธ", "ตร", "ชร", "รถ"];
/// Two consonants that are not sung, before the sign that says so.
const SILENT_PAIRS: &[&str] = &["ตร", "ทร", "ษณ", "กร", "ดร"];
/// These never end a syllable.
const NEVER_LAST: &str = "ฉฌผฝหอฮ";

/// The spelling says something else, or cannot say it: the start of a word, or a whole one.
#[rustfmt::skip]
const EXCEPTIONS: &[&str] = &[
    // One sound at the start, only in these words.
    "อยู่", "อย่า", "อย่าง", "อยาก", "จริง",
    // An end that is not sung, without the sign that says so.
    "ชาติ", "ญาติ", "ธาตุ", "เหตุ", "บัติ", "วัติ", "มัติ", "ภูมิ", "เกียรติ", "จักร", "มุทร", "มัคร", "พรหม",
    "พราหมณ์", "หาริย์",
    // Two syllables, where the rules see one or cut in another place.
    "เพ|ลา", "ผ|ลิต", "พ|ลัง", "ก|วี", "ก|รุ|ณา", "ส|รุป", "ป|ริญ|ญา", "ป|ริ|มาณ", "บ|ริ", "ท|ร|มาน", "ม|ก|รา",
    "รา|ตรี", "เท|ว|ดา", "โท|ร|ศัพท์", "โท|ร|ทัศน์", "ม|ร|ดก", "ตา|กลม", "สน|ท|นา", "เส|น่ห์", "เส|มือน", "ส|วรรค์", "ขรุ|ขระ",
];

const SYLLABLE: u32 = 10;
/// A consonant that is sung alone, as in ข|นม. The first one of a word is more likely than one inside it,
/// and the last one is hardly ever alone.
const ALONE_FIRST: u32 = 14;
const ALONE_INSIDE: u32 = 15;
const ALONE_LAST: u32 = 25;
/// อ and ว inside a word are more often a vowel than the start of a syllable without one.
const VOWEL_AS_START: u32 = 8;
/// A syllable that reaches over the edge of a word.
const OVER_AN_EDGE: u32 = 20;
/// A letter that is written again and again, as in มากกกก.
const REPEATED: u32 = 1;
/// What cannot be read stays with the syllable before it.
const UNREADABLE: u32 = 100;

/// The cheapest way to come to a place in the text.
#[derive(Clone, Copy)]
struct Way {
    cost: u32,
    /// Where its last step starts.
    from: usize,
    /// Whether that step belongs to the syllable before it.
    is_rest: bool,
}

/// Where the syllables of `text` start. `words` has the edges between its words, in order. The first start is
/// not 0 when the text starts in the middle of a syllable.
pub(super) fn syllables(text: &str, words: &[usize]) -> Vec<usize> {
    let mut ways = Ways::new(text, words);
    for (at, letter) in text.char_indices() {
        ways.add_syllables(at);
        ways.add_exceptions(at);
        let is_repeated = is_repeated(text, at, letter);
        let cost = if is_repeated { REPEATED } else { UNREADABLE };
        ways.step(at, at + letter.len_utf8(), cost, true);
    }
    ways.starts()
}

struct Ways<'a> {
    text: &'a str,
    words: Vec<usize>,
    /// For each byte of the text, and its end.
    ways: Vec<Option<Way>>,
}

impl<'a> Ways<'a> {
    fn new(text: &'a str, words: &[usize]) -> Self {
        // Nothing sung starts with า. When the dictionary finds a word there, both of its edges are mistakes,
        // as in มีด|า|ว for มีดาว.
        let can_start = |at: usize| text[at..].starts_with(starts_syllable);
        let befores = std::iter::once(&0).chain(words);
        let edges = befores
            .zip(words)
            .filter(|(before, at)| can_start(**before) && can_start(**at));
        Self {
            text,
            words: edges.map(|(_, at)| *at).collect(),
            ways: vec![None; text.len() + 1],
        }
    }

    fn add_syllables(&mut self, at: usize) {
        let rest = &self.text[at..];
        for after in SHAPES.iter().flat_map(|shape| endings(shape, rest)) {
            self.add(at, after, SYLLABLE);
        }
        let is_vowel = rest.starts_with(['อ', 'ว']) && !self.is_edge(at);
        let more = if is_vowel { VOWEL_AS_START } else { 0 };
        for after in endings(NO_VOWEL, rest) {
            self.add(at, after, SYLLABLE + more);
        }
        if let Some(after) = rest.strip_prefix(is_consonant) {
            let cost = self.alone(at, self.text.len() - after.len());
            self.add(at, after, cost);
        }
    }

    fn add_exceptions(&mut self, at: usize) {
        let rest = &self.text[at..];
        for exception in EXCEPTIONS {
            self.add_exception(rest, exception);
        }
    }

    fn add_exception(&mut self, text: &'a str, exception: &str) {
        let mut rests = vec![text];
        for syllable in exception.split('|') {
            let Some(after) = rests[rests.len() - 1].strip_prefix(syllable) else {
                return;
            };
            rests.push(after);
        }
        for syllable in rests.windows(2) {
            self.add(self.text.len() - syllable[0].len(), syllable[1], 0);
        }
    }

    fn is_edge(&self, at: usize) -> bool {
        at == 0 || at == self.text.len() || self.words.binary_search(&at).is_ok()
    }

    fn alone(&self, from: usize, to: usize) -> u32 {
        if self.is_edge(to) {
            ALONE_LAST
        } else if self.is_edge(from) {
            ALONE_FIRST
        } else {
            ALONE_INSIDE
        }
    }

    /// Adds a syllable that starts at `from` and has `after` behind it.
    fn add(&mut self, from: usize, after: &str, cost: u32) {
        let to = self.text.len() - after.len();
        let first = self.words.partition_point(|edge| *edge <= from);
        let end = self.words.partition_point(|edge| *edge < to);
        let over = end.saturating_sub(first) as u32;
        self.step(from, to, cost + OVER_AN_EDGE * over, false);
    }

    /// Of two ways with the same cost, the one with the shorter last syllable wins: มาต|รา and not มา|ตรา.
    fn step(&mut self, from: usize, to: usize, cost: u32, is_rest: bool) {
        let before = self.ways[from].map_or(0, |way| way.cost);
        let cost = before + cost;
        if self.ways[to].is_none_or(|way| cost <= way.cost) {
            self.ways[to] = Some(Way {
                cost,
                from,
                is_rest,
            });
        }
    }

    fn starts(&self) -> Vec<usize> {
        let mut starts = Vec::new();
        let mut at = self.text.len();
        while let Some(way) = self.ways[at] {
            if !way.is_rest {
                starts.push(way.from);
            }
            at = way.from;
        }
        starts.reverse();
        starts
    }
}

/// What can follow a syllable of this shape at the start of the text.
fn endings<'a>(shape: &str, text: &'a str) -> Vec<&'a str> {
    let mut rests = vec![text];
    for part in shape.chars() {
        rests = rests
            .into_iter()
            .flat_map(|rest| without_part(part, rest))
            .collect();
    }
    rests.into_iter().map(without_silent).collect()
}

fn without_part(part: char, text: &str) -> Vec<&str> {
    match part {
        'K' if text.starts_with(is_consonant) => without_one_of(PAIRS, text, is_consonant),
        'K' => Vec::new(),
        'T' => vec![text.strip_prefix(is_tone_mark).unwrap_or(text)],
        'F' => without_last(text),
        'f' => [vec![text], without_last(text)].concat(),
        letter => text.strip_prefix(letter).into_iter().collect(),
    }
}

fn without_last(text: &str) -> Vec<&str> {
    let is_last = |c| is_consonant(c) && !NEVER_LAST.contains(c);
    let mut rests = without_one_of(LAST_PAIRS, text, is_last);
    // Another consonant can follow a silent one, as in ฟิล์ม.
    let after_silent = text.strip_prefix(is_consonant);
    let after_silent = after_silent.and_then(|rest| rest.strip_prefix(SILENT));
    rests.extend(after_silent.and_then(|rest| rest.strip_prefix(is_last)));
    rests
}

fn without_one_of<'a>(
    pairs: &[&str],
    text: &'a str,
    is_single: impl Fn(char) -> bool,
) -> Vec<&'a str> {
    let pairs = pairs.iter().filter_map(|pair| text.strip_prefix(pair));
    pairs.chain(text.strip_prefix(is_single)).collect()
}

/// Leaves out what is written but not sung, as in จันทร์ and พันธุ์.
fn without_silent(text: &str) -> &str {
    let pair = without_one_of(SILENT_PAIRS, text, |_| false);
    let single = text.strip_prefix(is_consonant);
    let single = single.map(|rest| rest.strip_prefix(['ิ', 'ุ']).unwrap_or(rest));
    let mut rests = pair.into_iter().chain(single);
    rests
        .find_map(|rest| rest.strip_prefix(SILENT))
        .unwrap_or(text)
}

fn is_consonant(c: char) -> bool {
    ('ก'..='ฮ').contains(&c) && c != 'ฤ' && c != 'ฦ'
}

/// ๆ says the word before it again, so it is sung like one.
fn starts_syllable(c: char) -> bool {
    is_consonant(c) || matches!(c, 'ฤ' | 'เ'..='ไ' | 'ๆ')
}

fn is_tone_mark(c: char) -> bool {
    ('\u{0E48}'..='\u{0E4B}').contains(&c)
}

const SILENT: char = '\u{0E4C}';

/// Whether this is not the first of at least three equal letters.
fn is_repeated(text: &str, at: usize, letter: char) -> bool {
    let mut before = text[..at].chars().rev();
    let after = text[at..].chars().nth(1);
    before.next() == Some(letter) && [before.next(), after].contains(&Some(letter))
}

#[cfg(test)]
mod tests;
