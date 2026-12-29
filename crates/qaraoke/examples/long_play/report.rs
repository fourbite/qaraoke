//! What happened during the run, and whether it was good enough.
//!
//! Every line is written at once, so a run that crashes leaves all that came before. Such a report has no
//! result, and that is not a yes.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Write},
    mem::Discriminant,
    path::Path,
    time::Duration,
};

use qaraoke_engine::DropoutCount;

use crate::schedule::{Action, KINDS};

/// More than this is a leak. Two hours are long enough for a small one to get there.
const GROWTH: u64 = 10 * MB;
const MB: u64 = 1 << 20;

/// The targets of the requirements, section 4.
const LAUNCH: Duration = Duration::from_secs(2);
const SEARCH: Duration = Duration::from_millis(50);
const MEMORY: u64 = 300 * MB;

/// How long N-4 asks for.
const NIGHT: Duration = Duration::from_secs(2 * 60 * 60);

/// What was measured before the run. `None` when that was not possible.
#[derive(Clone, Copy, Default)]
pub struct Numbers {
    /// Until the picker could be used, in the slowest of a few launches.
    pub picker: Option<Duration>,
    pub search: Option<Duration>,
    /// Of the app with its window and its speaker open.
    pub memory: Option<u64>,
    /// Nobody wanted the app to be launched, so what comes from that is no failure.
    pub without_launches: bool,
}

#[derive(Default)]
pub struct Report {
    file: Option<File>,
    pub text: String,
    pub errors: usize,
    pub dropouts: DropoutCount,
    /// In bytes, from the start to the end at equal distances.
    pub memory: Vec<Option<u64>>,
    /// Songs that started, and how many of them came to their end.
    pub started: usize,
    pub ended: usize,
    pub done: HashSet<Discriminant<Action>>,
    /// How many looks found the microphone open, and how many there were. `None` for a run without one.
    pub microphone: Option<[usize; 2]>,
}

impl Report {
    pub fn new(path: &Path) -> io::Result<Self> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        Ok(Self {
            file: Some(File::create(path)?),
            ..Self::default()
        })
    }

    pub fn line(&mut self, text: &str) {
        println!("{text}");
        self.text.push_str(text);
        self.text.push('\n');
        // A report that is not whole must not look like a good one.
        if let Some(file) = &mut self.file {
            writeln!(file, "{text}").expect("the report can be written");
        }
    }

    pub fn at(&mut self, time: Duration, text: &str) {
        self.line(&format!("{}  {text}", clock(time)));
    }

    pub fn error(&mut self, time: Duration, text: &str) {
        self.errors += 1;
        self.at(time, &format!("ERROR: {text}"));
    }

    /// Notes whether the microphone listens at a moment when it should.
    pub fn listened(&mut self, is_listening: bool) {
        let [open, looks] = self.microphone.get_or_insert_default();
        *open += usize::from(is_listening);
        *looks += 1;
    }

    /// Notes what the speakers have counted since the last look, with the length of each new gap.
    pub fn count(&mut self, time: Duration, dropouts: DropoutCount, gaps: &[Duration]) {
        if dropouts != self.dropouts {
            self.dropouts = dropouts;
            let gaps: String = gaps.iter().map(|gap| format!(", {gap:.1?} gone")).collect();
            self.at(time, &format!("DROPOUT, so far {}{gaps}", kinds(dropouts)));
        }
    }

    pub fn measure(&mut self, time: Duration, memory: Option<u64>) {
        self.memory.push(memory);
        self.at(time, &format!("memory {}", megabytes(memory)));
    }

    /// Writes the result. Gives whether everything is as it has to be.
    pub fn finish(&mut self, length: Duration, numbers: Numbers) -> bool {
        let is_left_out = |check: &Check| {
            numbers.without_launches && [LAUNCH_CHECK, WINDOW_CHECK].contains(&check.name)
        };
        let checks = self.checks(numbers).into_iter();
        let checks: Vec<_> = checks.filter(|check| !is_left_out(check)).collect();
        self.line("");
        for check in &checks {
            let answer = if check.is_met { "yes" } else { "NO" };
            let Check { name, target, .. } = check;
            self.line(&format!(
                "{answer:3}  {name}: {}, target {target}",
                check.measured
            ));
        }
        let is_met = checks.iter().all(|check| check.is_met);
        if numbers.without_launches {
            self.line("Launches were not measured, as asked: N-1, and N-5 with the window");
        }
        self.line("Not looked at here: N-3, N-6 and N-7");
        if length < NIGHT {
            self.line("This was a short run. N-4 asks for two hours");
        }
        let answer = if is_met { "YES" } else { "NO" };
        self.line(&format!("Result: {answer}, for {}", clock(length)));
        is_met
    }

    fn checks(&self, numbers: Numbers) -> Vec<Check> {
        let memory: Option<Vec<u64>> = self.memory.iter().copied().collect();
        let growth = memory.as_deref().and_then(growth);
        let most = memory.and_then(|memory| memory.into_iter().max());
        let time = |time: Option<Duration>| time.map_or(MISSING.to_owned(), |t| format!("{t:.1?}"));
        let at_most_300 = "300 MB or less";
        // It needs a moment at the start of each song.
        let microphone = self.microphone.map(|[open, looks]| Check {
            name: "Microphone",
            target: "open for 90% of the songs",
            measured: format!("{open} of {looks} looks"),
            is_met: open * 10 >= looks * 9,
        });
        let checks = [
            Check {
                name: "Dropouts (N-4)",
                target: "none",
                measured: kinds(self.dropouts),
                is_met: self.dropouts.total() == 0,
            },
            Check {
                name: "Errors",
                target: "none",
                measured: self.errors.to_string(),
                is_met: self.errors == 0,
            },
            // Without this, silence would be a good run.
            Check {
                name: "Played",
                target: "songs to their end and every kind of action",
                measured: format!(
                    "{} songs, {} to their end, {} of {KINDS} kinds of action",
                    self.started,
                    self.ended,
                    self.done.len()
                ),
                is_met: self.ended > 0 && self.done.len() == KINDS,
            },
            Check {
                name: "Growth of memory",
                target: "10 MB or less",
                measured: megabytes(growth),
                is_met: growth.is_some_and(|growth| growth <= GROWTH),
            },
            Check {
                name: "Most memory during the run (N-5)",
                target: at_most_300,
                measured: megabytes(most),
                is_met: most.is_some_and(|most| most <= MEMORY),
            },
            Check {
                name: WINDOW_CHECK,
                target: at_most_300,
                measured: megabytes(numbers.memory),
                is_met: numbers.memory.is_some_and(|memory| memory <= MEMORY),
            },
            Check {
                name: LAUNCH_CHECK,
                target: "2 s or less",
                measured: time(numbers.picker),
                is_met: numbers.picker.is_some_and(|picker| picker <= LAUNCH),
            },
            Check {
                name: "Search (N-2)",
                target: "50 ms or less",
                measured: time(numbers.search),
                is_met: numbers.search.is_some_and(|search| search <= SEARCH),
            },
        ];
        checks.into_iter().chain(microphone).collect()
    }
}

fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours}:{minutes:02}:{:02}", seconds % 60)
}

const MISSING: &str = "not measured";

/// The checks that need the window of the app.
const LAUNCH_CHECK: &str = "Launch (N-1)";
const WINDOW_CHECK: &str = "Memory of the app with its window (N-5)";

struct Check {
    name: &'static str,
    target: &'static str,
    measured: String,
    is_met: bool,
}

fn kinds(count: DropoutCount) -> String {
    let DropoutCount {
        late,
        slow,
        silent,
        reported,
    } = count;
    let total = count.total();
    format!("{total} ({late} late, {slow} slow, {silent} silent, {reported} reported)")
}

pub fn megabytes(bytes: Option<u64>) -> String {
    bytes.map_or(MISSING.to_owned(), |bytes| {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    })
}

/// How much more there is in the second half than in the first, by the middle of each. The first quarter
/// does not count, because the app still takes what it needs. `None` when there is too little to tell.
fn growth(memory: &[u64]) -> Option<u64> {
    let steady = &memory[memory.len() / 4..];
    let (first, second) = steady.split_at(steady.len() / 2);
    let middle = |half: &[u64]| {
        let mut half = half.to_vec();
        half.sort_unstable();
        half.get(half.len() / 2).copied()
    };
    (steady.len() >= 6).then(|| Some(middle(second)?.saturating_sub(middle(first)?)))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::schedule;

    fn good() -> (Report, Numbers) {
        let report = Report {
            memory: vec![Some(200 * MB); 12],
            started: 1,
            ended: 1,
            done: schedule(1, Duration::from_secs(120))
                .iter()
                .map(|(_, action)| action.kind())
                .collect(),
            ..Report::default()
        };
        let numbers = Numbers {
            picker: Some(LAUNCH),
            search: Some(SEARCH),
            memory: Some(MEMORY),
            without_launches: false,
        };
        (report, numbers)
    }

    /// The checks that are not met after this change to a good run.
    fn not_met(change: impl FnOnce(&mut Report, &mut Numbers)) -> Vec<&'static str> {
        let (mut report, mut numbers) = good();
        change(&mut report, &mut numbers);
        let checks = report.checks(numbers);
        let names: Vec<_> = checks
            .iter()
            .filter(|c| !c.is_met)
            .map(|c| c.name)
            .collect();
        assert_eq!(report.finish(NIGHT, numbers), names.is_empty());
        let answer = if names.is_empty() { "YES" } else { "NO" };
        let end = format!("N-7\nResult: {answer}, for 2:00:00\n");
        assert!(report.text.ends_with(&end), "{}", report.text);
        names
    }

    #[test]
    fn a_run_on_its_targets_is_a_yes() {
        assert_eq!(not_met(|_, _| {}), [""; 0]);
    }

    #[test]
    fn one_thing_over_its_target_is_a_no() {
        let more = Duration::from_nanos(1);
        assert_eq!(not_met(|r, _| r.dropouts.late = 1), ["Dropouts (N-4)"]);
        assert_eq!(not_met(|r, _| r.error(more, "x")), ["Errors"]);
        assert_eq!(
            not_met(|_, n| n.picker = Some(LAUNCH + more)),
            ["Launch (N-1)"]
        );
        assert_eq!(
            not_met(|_, n| n.search = Some(SEARCH + more)),
            ["Search (N-2)"]
        );
        let window = "Memory of the app with its window (N-5)";
        assert_eq!(not_met(|_, n| n.memory = Some(MEMORY + 1)), [window]);
        assert_eq!(not_met(|r, _| r.ended = 0), ["Played"]);
        assert_eq!(
            not_met(|r, _| _ = r.done.remove(&Action::Skip.kind())),
            ["Played"]
        );
        let run = "Most memory during the run (N-5)";
        assert_eq!(not_met(|r, _| r.memory[3] = Some(MEMORY + 1)), [run]);
    }

    #[test]
    fn a_microphone_that_was_seldom_open_is_a_no() {
        let looks = |open| move |r: &mut Report, _: &mut Numbers| r.microphone = Some([open, 100]);
        assert_eq!(not_met(looks(90)), [""; 0]);
        assert_eq!(not_met(looks(89)), ["Microphone"]);
        let mut report = Report::default();
        report.listened(true);
        report.listened(false);
        assert_eq!(report.microphone, Some([1, 2]));
    }

    #[test]
    fn a_short_run_says_that_it_is_one() {
        let (mut report, numbers) = good();
        assert!(report.finish(Duration::from_secs(600), numbers));
        let end = "This was a short run. N-4 asks for two hours\nResult: YES, for 0:10:00\n";
        assert!(report.text.ends_with(end), "{}", report.text);
    }

    #[test]
    fn what_was_not_measured_is_a_no() {
        assert_eq!(not_met(|_, n| *n = Numbers::default()).len(), 3);
        assert_eq!(not_met(|r, _| r.memory[5] = None).len(), 2);
        assert_eq!(not_met(|r, _| r.memory.truncate(6)), ["Growth of memory"]);
    }

    #[test]
    fn launches_that_nobody_wanted_are_no_failure() {
        let run = |without_launches| {
            let (mut report, numbers) = good();
            let numbers = Numbers {
                without_launches,
                search: numbers.search,
                ..Numbers::default()
            };
            (report.finish(NIGHT, numbers), report.text)
        };
        let (is_met, text) = run(true);
        assert!(is_met, "{text}");
        assert!(text.contains("Launches were not measured, as asked"));
        assert!(!text.contains("Launch (N-1)"), "{text}");
        let (is_met, text) = run(false);
        assert!(!is_met, "{text}");
        assert!(!text.contains("as asked"), "{text}");
    }

    #[test]
    fn the_last_megabyte_that_is_allowed_is_a_yes() {
        assert_eq!(not_met(|r, _| r.memory[3] = Some(MEMORY)), [""; 0]);
        let steps = |more| {
            move |r: &mut Report, _: &mut Numbers| {
                r.memory[8..].fill(Some(200 * MB + more));
            }
        };
        assert_eq!(not_met(steps(GROWTH)), [""; 0]);
        assert_eq!(not_met(steps(GROWTH + 1)), ["Growth of memory"]);
        assert_eq!(growth(&[MB; 7]), Some(0));
        assert_eq!(growth(&[MB; 6]), None);
    }

    #[test]
    fn a_leak_is_seen_and_a_level_line_is_none() {
        let line = |mb: fn(u64) -> u64| (0..120).map(|m| mb(m) * MB).collect::<Vec<_>>();
        assert_eq!(growth(&line(|_| 200)), Some(0));
        assert_eq!(growth(&line(|minute| 100 + minute)), Some(45 * MB));
        // The start does not count, and neither does one high moment.
        assert_eq!(growth(&line(|minute| 50 + minute.min(25) * 6)), Some(0));
        assert_eq!(
            growth(&line(|minute| if minute == 100 { 290 } else { 200 })),
            Some(0)
        );
        assert_eq!(growth(&line(|minute| 300 - minute)), Some(0));
    }

    #[test]
    fn a_dropout_is_written_when_it_is_new() {
        let mut report = Report::default();
        let count = DropoutCount {
            slow: 2,
            ..DropoutCount::default()
        };
        for second in [3661, 3662] {
            report.count(Duration::from_secs(second), count, &[]);
        }
        let line = "1:01:01  DROPOUT, so far 2 (0 late, 2 slow, 0 silent, 0 reported)\n";
        assert_eq!(report.text, line);

        let mut report = Report::default();
        let count = DropoutCount {
            late: 2,
            ..DropoutCount::default()
        };
        let gaps = [58_000, 7_250].map(Duration::from_micros);
        report.count(Duration::ZERO, count, &gaps);
        let line = "(2 late, 0 slow, 0 silent, 0 reported), 58.0ms gone, 7.2ms gone\n";
        assert!(report.text.ends_with(line), "{}", report.text);
    }
}
