"""The decisions of the gate, and whole runs of it with a cargo that only plays its part."""

import contextlib
import io
import json
import math
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import gate


def lines(text):
    return text.strip("\n").split("\n")


SOURCE = lines(
    """
pub fn heard(&self) -> u8 {
    self.0
}

impl Store {
    #[cfg(test)]
    pub fn refuse(
        &self,
    ) {
        self.set(true);
    }

    fn save(&self) {}
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;

#[cfg(test)]
mod tests {
    use super::*;
}
"""
)


class Scope(unittest.TestCase):
    def test_only_the_code_of_the_crates_is_judged(self):
        self.assertTrue(gate.in_scope("crates/qaraoke-song/src/kar.rs"))
        self.assertTrue(gate.in_scope("crates/qaraoke-library/src/store/schema.rs"))
        self.assertTrue(gate.in_scope("crates/qaraoke/src/main_window/menu.rs"))
        for path in [
            "crates/qaraoke/src/main_window/tests/menu.rs",
            "crates/qaraoke/examples/stage.rs",
            "crates/qaraoke/build.rs",
            "crates/qaraoke-song/src/kar/tests.rs",
            "crates/qaraoke-song/src/random_tests.rs",
            "crates/qaraoke-song/src/test_files.rs",
            "crates/qaraoke-engine/tests/render.rs",
            "crates/qaraoke-engine/examples/play.rs",
            "crates/qaraoke-song/Cargo.toml",
            "crates/qaraoke-song/src/notes.txt",
        ]:
            self.assertFalse(gate.in_scope(path), path)

    def test_test_items_end_where_their_block_ends(self):
        self.assertEqual(gate.test_lines(SOURCE), {*range(6, 12), *range(16, 19), *range(20, 24)})
        self.assertEqual(gate.test_lines(["#[cfg(test)]", "mod a;", "#[cfg(test)]", "mod b;", "mod c;"]), {1, 2, 3, 4})


class OtherSystems(unittest.TestCase):
    def setUp(self):
        patch = mock.patch.object(gate, "SYSTEM", {"unix", 'target_os = "linux"'})
        patch.start()
        self.addCleanup(patch.stop)

    def test_a_condition_says_whether_the_code_is_compiled_here(self):
        for condition, expected in [
            ("unix", True),
            ("windows", False),
            ('target_os = "macos"', False),
            ('target_os = "linux"', True),
            ("not(windows)", True),
            ("not(unix)", False),
            ('any(target_os = "macos", windows)', False),
            ('any(target_os = "macos", unix)', True),
            ('not(any(target_os = "macos", windows))', True),
            ('all(unix, not(target_os = "macos"))', True),
            ("all(unix, windows)", False),
            # Nobody here knows these, so the code is judged.
            ("test", None),
            ('feature = "a, b"', None),
            ("not(debug_assertions)", None),
            ("any(windows, debug_assertions)", None),
            ("all(unix, debug_assertions)", None),
            # One part is enough to know.
            ("all(test, windows)", False),
            ("any(unix, debug_assertions)", True),
        ]:
            self.assertIs(gate.holds(condition), expected, condition)

    def test_the_lines_of_other_systems_end_where_their_item_ends(self):
        source = lines(
            """
#[cfg(target_os = "macos")]
mod menu;
#[cfg(not(windows))]
mod native {
    fn here() {}
}
fn bind() {
    #[cfg(windows)]
    for a in [
        1,
    ] {
        bind(a);
    }
    both();
    #[cfg(target_os = "macos")]
    let window = actions(window);
}
"""
        )
        self.assertEqual(gate.other_system_lines(source), {1, 2, *range(8, 14), 15, 16})

    def test_a_file_is_left_out_with_the_line_that_brings_it_in(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name, text in {
                "lib.rs": "mod window;\n#[cfg(test)]\nmod off_screen;\n#[cfg(windows)]\nmod registry;\n",
                "off_screen.rs": "fn a() {}\n",
                "registry.rs": "mod keys;\n",
                "registry/keys.rs": "fn a() {}\n\nfn b() {}\n",
                "window.rs": '#[cfg(target_os = "macos")]\npub(super) mod menu;\nmod registry;\n',
                "window/menu.rs": "fn a() {}\n",
                "window/registry.rs": "fn a() {}\n",
            }.items():
                path = root / "crates/qaraoke/src" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text)

            def found(what):
                return {path.removeprefix("crates/qaraoke/src/"): lines for path, lines in gate.hidden(root, what).items() if lines}

            self.assertEqual(found(gate.test_lines), {"lib.rs": {2, 3}, "off_screen.rs": {1}})
            others = {"lib.rs": {4, 5}, "registry.rs": {1}, "registry/keys.rs": {1, 2, 3}, "window.rs": {1, 2}, "window/menu.rs": {1}}
            self.assertEqual(found(gate.other_system_lines), others)


class Diff(unittest.TestCase):
    def test_added_lines_count_and_deletions_do_not(self):
        diff = lines(
            """
diff --git a/crates/x.rs b/crates/x.rs
--- a/crates/x.rs
+++ b/crates/x.rs
@@ -3 +3,2 @@ fn a() {
-old
+new
+++ looks like a header
@@ -9,2 +10,0 @@
-gone
-gone
@@ -20,0 +20 @@
+one
diff --git a/gone.rs b/gone.rs
--- a/gone.rs
+++ /dev/null
@@ -1,2 +0,0 @@
-a
-b
diff --git a/z.rs b/z.rs
--- a/z.rs
+++ b/z.rs
@@ -7 +7 @@
-old
\\ No newline at end of file
+++ b/looks/like/a/file.rs
\\ No newline at end of file
@@ -8,0 +9 @@
+end
"""
        )
        self.assertEqual(gate.added_lines(diff), {"crates/x.rs": {3, 4, 20}, "z.rs": {7, 9}})
        self.assertEqual(gate.added_lines(["+++ b/a.rs", "@@ -0,0 +1 @@", "+a"]), {"a.rs": {1}})


class Waivers(unittest.TestCase):
    def test_a_reason_covers_its_own_line_or_the_statement_below(self):
        source = lines(
            """
    a(); // untested: the system never says so
    // untested: needs a real speaker,
    // which no test has
    let stream = open(
        device,
    );
    b();
    // untested:
    c();
"""
        )
        reasons = gate.waivers(source)
        self.assertEqual(sorted(reasons), [1, 4, 5, 6])
        self.assertEqual(reasons[1], "the system never says so")
        self.assertEqual(reasons[5], "needs a real speaker,")

    def test_a_reason_covers_no_more_than_its_statement(self):
        for source, covered in [
            (["// untested: why"], []),
            (["fn f() {", "    // untested: why", "    a", "}", "b();"], [3]),
            (["// untested: why", "#[inline]", "", "fn f() {", "    a", "}", "b();"], [2, 3, 4, 5, 6]),
            (["// untested: why", "let a = b", "    .c()", "    .d();", "b();"], [2, 3, 4]),
            (["// untested: why", "A => b,", "C => d,"], [2]),
            (["// untested: why", "fn f(", "    a: u8,", ") {", "    a;", "}", "b();"], [2, 3, 4, 5, 6]),
            (["// untested: why", "a", "b"], [2, 3]),
        ]:
            self.assertEqual(sorted(gate.waivers(source)), covered, source)


class Coverage(unittest.TestCase):
    LCOV = "SF:/w/crates/x.rs\nDA:3,0\nDA:4,2\nDA:5,0\nend_of_record\nSF:/elsewhere/y.rs\nDA:1,0\nend_of_record\n"

    def test_reads_the_hits_of_our_files(self):
        self.assertEqual(gate.read_lcov(self.LCOV, "/w"), {"crates/x.rs": {3: 0, 4: 2, 5: 0}})

    def test_only_changed_lines_without_a_hit_are_named(self):
        hits = gate.read_lcov(self.LCOV, "/w")
        self.assertEqual(gate.uncovered({"crates/x.rs": {3, 4, 9}}, hits), [("crates/x.rs", 3)])


    def test_a_test_that_goes_away_is_noticed(self):
        self.assertEqual(len(gate.coverage_drop(8, 7, 0)), 1)
        self.assertEqual(gate.coverage_drop(8, 7, 1), [])
        self.assertEqual(gate.coverage_drop(6, 7, 0), [])
        self.assertEqual(gate.coverage_drop(8, None, 0), [])


def scored(name, crap, first=1, last=9):
    return gate.Function("crates/x.rs", name, first, last, crap)


class Crap(unittest.TestCase):
    def test_ten_is_too_much_for_a_changed_function(self):
        functions = [scored("fine", 9.99), scored("over", 10.0), scored("elsewhere", 50.0, 20, 30)]
        problems = gate.crap_problems(functions, {"crates/x.rs": {5}}, {})
        self.assertEqual(len(problems), 1)
        self.assertIn("over", problems[0])

    def test_the_first_and_the_last_line_belong_to_a_function(self):
        for line, found in [(1, False), (2, True), (9, True), (10, False)]:
            self.assertEqual(gate.touched({"x.rs": {line}}, "x.rs", 2, 9), found, line)

    def test_an_old_function_may_stay_as_it_was_but_not_get_worse(self):
        before = {("crates/x.rs", "old"): 12.0}
        changed = {"crates/x.rs": {5}}
        self.assertEqual(gate.crap_problems([scored("old", 12.0)], changed, before), [])
        self.assertEqual(len(gate.crap_problems([scored("old", 12.1)], changed, before)), 1)


class Duplicates(unittest.TestCase):
    def test_a_pair_is_new_when_it_touches_the_change_and_the_base_has_no_such_pair(self):
        def pair(left, right, line):
            return gate.Pair(0.9, ("a.rs", left, line, line + 5), ("b.rs", right, 1, 9))

        now = [pair("old", "same", 1), pair("new", "same", 10), pair("untouched", "same", 40)]
        before = [pair("old", "same", 30)]
        found = gate.new_pairs(now, before, {"a.rs": {3, 12}})
        self.assertEqual([one.left[1] for one in found], ["new"])

    def test_a_second_copy_with_the_same_names_is_new(self):
        pair = gate.Pair(0.9, ("a.rs", "fmt", 1, 9), ("b.rs", "fmt", 1, 9))
        self.assertEqual(gate.new_pairs([pair, pair], [pair], {"a.rs": {3}}), [pair])


BASELINE_LOG = """
     Running unittests src/lib.rs (target/debug/deps/qaraoke_song-0123456789abcdef)
running 12 tests
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/render.rs (target/debug/deps/render-fedcba9876543210)
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
   Doc-tests qaraoke_song
running 1 test
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
"""

KILLED_LOG = """
running 12 tests
test kar::tests::reads ... FAILED
test result: FAILED. 11 passed; 1 failed; 0 ignored
error: test failed, to rerun pass `-p qaraoke-song --lib`
"""

UNVIABLE_LOG = """
error[E0277]: the trait bound is not satisfied
  --> crates/qaraoke-song/src/kar.rs:7:5
error: could not compile `qaraoke-song` (lib) due to 1 previous error
"""


def outcome(summary):
    return {
        "summary": summary,
        "scenario": {
            "Mutant": {
                "name": "crates/qaraoke-song/src/kar.rs:7:5: replace a with b",
                "file": "crates/qaraoke-song/src/kar.rs",
                "package": "qaraoke-song",
                "span": {"start": {"line": 7, "column": 5}, "end": {"line": 7, "column": 6}},
            }
        },
    }


class Mutation(unittest.TestCase):
    def test_counts_the_tests_of_each_program(self):
        self.assertEqual(gate.test_counts(BASELINE_LOG), {"qaraoke_song": 12, "render": 3})

    def test_counts_the_tests_of_a_verbose_run_too(self):
        log = """
     Running `/rust/bin/rustc --crate-name qaraoke_song crates/qaraoke-song/src/lib.rs -C extra-filename=-0123456789abcdef`
     Running `/tmp/copy/target/debug/build/qaraoke-song/0123456789abcdef/out/qaraoke_song-0123456789abcdef`
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running `/rust/bin/rustdoc --crate-name qaraoke_song --test crates/qaraoke-song/src/lib.rs`
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
"""
        self.assertEqual(gate.test_counts(log), {"qaraoke_song": 12})

    def test_colours_do_not_hide_the_counts(self):
        coloured = BASELINE_LOG.replace("     Running", "\x1b[1m\x1b[92m     Running\x1b[0m").replace("ok.", "\x1b[32mok\x1b[0m.")
        self.assertEqual(gate.test_counts(coloured), {"qaraoke_song": 12, "render": 3})

    def test_the_control_wants_the_same_tests_in_the_copy(self):
        good = {"qaraoke_song": 12, "render": 3}
        packages = {"qaraoke-song"}
        self.assertIsNone(gate.control_problem("Success", {"qaraoke_song": 12}, good, packages))
        for summary, copy in [
            ("Failure", {"qaraoke_song": 12}),
            ("Success", {"qaraoke_song": 11}),
            ("Success", {"qaraoke_song": 0}),
            ("Success", {"render": 3}),
            ("Success", {}),
        ]:
            self.assertIsNotNone(gate.control_problem(summary, copy, good, packages), (summary, copy))

    def test_a_kill_needs_a_test_that_ran_and_failed(self):
        self.assertEqual(gate.verdict(outcome("CaughtMutant"), KILLED_LOG), "killed")
        self.assertEqual(gate.verdict(outcome("Timeout"), "running 12 tests\n"), "killed")
        without_a_start = KILLED_LOG.replace("running 12 tests", "")
        for log in ["", "error: could not execute process", without_a_start, KILLED_LOG + "(signal: 9, SIGKILL: kill)", KILLED_LOG + "No space left on device"]:
            self.assertEqual(gate.verdict(outcome("CaughtMutant"), log), "unknown", log)
        self.assertEqual(gate.verdict(outcome("Timeout"), "Compiling qaraoke-song"), "unknown")

    def test_a_mutant_that_does_not_compile_needs_an_error_in_its_file(self):
        self.assertEqual(gate.verdict(outcome("Unviable"), UNVIABLE_LOG), "unviable")
        self.assertEqual(gate.verdict(outcome("Unviable"), "error: linking with `cc` failed"), "unknown")
        for log in [UNVIABLE_LOG.replace("error[E0277]", "warning"), "  --> crates/qaraoke-song/src/kar.rs:7:5"]:
            self.assertEqual(gate.verdict(outcome("Unviable"), log), "unknown", log)

    def test_a_survivor_is_a_survivor(self):
        self.assertEqual(gate.verdict(outcome("MissedMutant"), ""), "survived")
        self.assertEqual(gate.verdict(outcome("Failure"), KILLED_LOG), "unknown")

    def test_the_budget_follows_the_change_between_its_limits(self):
        song, app = ["qaraoke-song"], ["qaraoke"]
        self.assertEqual(gate.budget(song), 12 * 60)
        self.assertEqual(gate.budget(song * 100_000), 60 * 60)
        self.assertEqual(gate.budget(song * 100), 60 + 750)
        self.assertEqual(gate.budget(app * 10), 1800 + 1650)
        self.assertEqual(gate.budget(["qaraoke-engine"] * 2 + song * 2 + app * 4), 90 + 60 + 1800 + 110 + 15 + 660)

    def test_every_crate_has_its_own_time(self):
        self.assertEqual(set(gate.PACES), set(gate.PACKAGES))

    def test_a_slow_machine_comes_to_the_end(self):
        # Part 5 of 16 of #154: 604 s for the unchanged code, then two at a time: 685 s for the mutant that builds GPUI
        # again, 159 s for each other one of the app, and 54 s for each one of another crate.
        slow = 604 + (685 + 10 * 159 + 14 * 54) / 2
        self.assertGreater(gate.budget(["qaraoke"] * 11 + ["qaraoke-library"] * 14), slow * 1.25)

    def test_mutants_that_run_all_tests_come_to_the_end(self):
        # #278 on a slow machine: 70 s for the unchanged code, then two at a time. Each one that survives runs all tests
        # of the engine, which took up to 106 s with its build.
        self.assertGreater(gate.budget(["qaraoke-engine"] * 19), 70 + 19 * 106 / 2)

    def test_a_small_change_of_the_library_comes_to_the_end(self):
        # Part 0 of 5 of #297 on a slow machine: 120 s for the unchanged code, then a result about every 100 s, with two
        # mutants at a time. 14 on one runner ran out of time (#301).
        mutants = ["qaraoke-library"] * 14
        on_one_runner = math.ceil(len(mutants) / len(gate.shards(mutants)))
        self.assertGreater(gate.budget(mutants[:on_one_runner]), (120 + on_one_runner * 100) * 1.25)

    def test_one_mutant_that_hangs_comes_to_the_end(self):
        # In the library: 120 s for the unchanged code, then 32 s to build and 451 s until the tests count as hung.
        self.assertGreater(gate.budget(["qaraoke-library"]), 120 + 32 + 451)

    def test_the_job_ends_later_than_the_gate(self):
        workflow = (Path(gate.__file__).parent.parent / ".github/workflows/quality.yml").read_text()
        job = re.search(r"^  mutants:\n(?:(?:    .*)?\n)+", workflow, re.M)[0]
        minutes = int(re.search(r"^    timeout-minutes: (\d+)$", job, re.M)[1])
        self.assertGreaterEqual(minutes * 60 - gate.LONGEST, 20 * 60)

    def test_a_larger_change_gets_more_runners(self):
        for packages, count in [
            ([], 1),
            (["qaraoke-song"] * 120, 1),
            (["qaraoke-song"] * 121, 2),
            (["qaraoke-engine"] * 16, 1),
            (["qaraoke-engine"] * 17, 2),
            (["qaraoke"] * 5, 1),
            (["qaraoke"] * 6, 2),
            (["qaraoke"] * 320, 32),
            (["qaraoke"] * 10_000, 32),
        ]:
            self.assertEqual(gate.shards(packages), [f"{number}/{count}" for number in range(count)], len(packages))
            # The usual share of a runner fits into its time.
            if len(packages) < 10_000:
                self.assertLess(gate.budget(packages[::count]), 60 * 60)

    def test_a_mutant_without_a_result_is_noticed(self):
        mutants = [gate.Mutant("a", "x.rs", 1, "killed"), gate.Mutant("b", "x.rs", 2, "unknown")]
        self.assertEqual(gate.unclear(mutants, 2), ["No clear verdict: b"])
        self.assertEqual(gate.unclear(mutants[:1], 3), ["2 mutants have no result"])


# Plays `cargo llvm-cov` and `cargo mutants`. What it answers is in the file beside it.
CARGO = """#!/usr/bin/env python3
import json, pathlib, re, resource, signal, sys, time
signal.signal(signal.SIGINT, signal.SIG_DFL)
play = json.loads((pathlib.Path(__file__).parent / "play.json").read_text())
arguments = sys.argv[1:]
def after(name):
    return pathlib.Path(arguments[arguments.index(name) + 1])
if arguments[0] == "llvm-cov":
    of_app = "app_" if "qaraoke" in arguments else ""
    after("--output-path").write_text(play.get(of_app + "lcov", ""))
    print(play.get(of_app + "tests", ""))
    sys.exit(play.get("status", 0))
left_out = [argument.split("=", 1)[1] for argument in arguments if argument.startswith("--exclude-re=")]
def runs(one):
    if one["scenario"] == "Baseline" or "delete field" in one["scenario"]["Mutant"]["name"]:
        return True  # The real one does not ask --exclude-re about the fields of a struct.
    return not any(re.search(name, one["scenario"]["Mutant"]["name"]) for name in left_out)
play["outcomes"] = [one for one in play["outcomes"] if runs(one)]
share, count = map(int, after("--shard").parts)
play["outcomes"][1:] = play["outcomes"][1:][share::count]
if "--list" in arguments:
    print(json.dumps([one["scenario"]["Mutant"] for one in play["outcomes"][1:]]))
    sys.exit()
folder = after("--output") / "mutants.out"
folder.mkdir(exist_ok=True)
(folder / "limit").write_text(str(resource.getrlimit(resource.RLIMIT_DATA)[0]))
for number, one in enumerate(play["outcomes"]):
    one["log_path"] = f"{number}.log"
    (folder / one["log_path"]).write_text(one["log"])
(folder / "outcomes.json").write_text(json.dumps({"outcomes": play["outcomes"]}))
time.sleep(play.get("sleep", 0))
sys.exit(play.get("mutants_status", 0))
"""

KAR = "crates/qaraoke-song/src/kar.rs"
OLD = """pub fn old(a: u8) -> u8 {
    a
}
"""
NEW = """
pub fn new(a: u8) -> u8 {
    let b = a + 1;
    let c = b * 2;
    c - a
}
"""


class WholeRun(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve() / "repository"
        self.bin = self.root.parent / "bin"
        self.bin.mkdir()
        (self.bin / "cargo").write_text(CARGO)
        (self.bin / "cargo").chmod(0o755)
        for name, value in {
            "ROOT": self.root,
            "OUTPUT": self.root / "target/quality",
            "LCOV": self.root / "target/coverage/rust/lcov.info",
        }.items():
            patch = mock.patch.object(gate, name, value)
            patch.start()
            self.addCleanup(patch.stop)
        path = f"{self.bin}:{os.environ['PATH']}"
        patch = mock.patch.dict(os.environ, {"PATH": path, "GITHUB_STEP_SUMMARY": str(self.root.parent / "summary.md")})
        patch.start()
        self.addCleanup(patch.stop)

        (self.root / KAR).parent.mkdir(parents=True)
        (self.root / ".gitignore").write_text("/target\n")
        (self.root / KAR).write_text(OLD)
        self.git("init", "-q")
        self.commit()
        (self.root / KAR).write_text(OLD + NEW)
        self.play = {"tests": BASELINE_LOG, "lcov": self.lcov(1), "outcomes": [self.control(), self.mutant("CaughtMutant", KILLED_LOG)]}

    def git(self, *arguments):
        who = ["-c", "user.name=a", "-c", "user.email=a@example.com", "-c", "commit.gpgSign=false"]
        subprocess.run(["git", *who, *arguments], cwd=self.root, check=True)

    def commit(self):
        self.git("add", "-A")
        self.git("commit", "-qm", "before")

    def lcov(self, hits):
        lines = "".join(f"DA:{line},{1 if line < 4 else hits}\n" for line in range(1, 10) if line != 4)
        return f"SF:{self.root / KAR}\n{lines}end_of_record\n"

    def control(self):
        phases = [{"phase": "Build", "duration": 516.4}, {"phase": "Test", "duration": 88.8}]
        return {"scenario": "Baseline", "summary": "Success", "log": BASELINE_LOG, "phase_results": phases}

    def mutant(self, summary, log):
        return outcome(summary) | {"log": log}

    def judge(self, with_mutation=True):
        (self.bin / "play.json").write_text(json.dumps(self.play))
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            status = gate.judge("HEAD", with_mutation)
        return status, printed.getvalue()

    def test_good_code_passes(self):
        status, printed = self.judge()
        self.assertEqual(status, 0, printed)
        self.assertRegex(printed, r"Mutants: 1, {'killed': 1}, in \d{1,2} s of 720 s\.")
        self.assertIn("Control: the unchanged copy passes the same tests", printed)
        self.assertIn("### Mutation: passed", (self.root.parent / "summary.md").read_text())

    def test_the_report_shows_a_slow_machine(self):
        with mock.patch.object(gate, "processor", return_value="Some CPU @ 2 GHz"):
            _, printed = self.judge()
        self.assertIn("Machine: Some CPU @ 2 GHz. Unchanged code: build 516 s, test 89 s.", printed)

    def test_the_processor_has_a_name(self):
        self.assertTrue(gate.processor().strip())

    def test_mutation_waits_for_its_label(self):
        status, printed = self.judge(with_mutation=False)
        self.assertEqual(status, 0)
        self.assertIn("Mutation: not run yet", printed)
        self.assertFalse((self.root / "target/quality").exists())

    def test_a_share_of_the_mutants_is_judged_alone(self):
        self.play["outcomes"].append(self.mutant("MissedMutant", ""))
        for shard, expected in [("0/2", 0), ("1/2", 1)]:
            (self.bin / "play.json").write_text(json.dumps(self.play))
            printed = io.StringIO()
            with contextlib.redirect_stdout(printed):
                self.assertEqual(gate.judge("HEAD", True, shard), expected)
            self.assertIn("Mutants: 1,", printed.getvalue())

    def plan(self):
        (self.bin / "play.json").write_text(json.dumps(self.play))
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed), mock.patch("sys.argv", ["gate.py", "--base", "HEAD", "--plan"]):
            self.assertEqual(gate.main(), 0)
        return printed.getvalue()

    def test_the_plan_counts_the_mutants_of_the_change(self):
        self.play["outcomes"] += [self.mutant("CaughtMutant", KILLED_LOG)] * 120
        self.assertEqual(self.plan(), 'shards=["0/2", "1/2"]\n')
        (self.root / KAR).write_text(OLD)
        self.assertEqual(self.plan(), 'shards=["0/1"]\n')

    def test_a_line_without_a_test_fails_and_stops_mutation(self):
        self.play["lcov"] = self.lcov(0)
        status, printed = self.judge()
        self.assertEqual(status, 1)
        self.assertIn(f"- No test runs {KAR}:6", printed)
        self.assertIn("37.5 % of the lines, 5 without a test and without a reason", printed)
        self.assertIn("Mutation: not run, because", printed)

    def test_a_command_that_fails_ends_the_gate(self):
        with self.assertRaises(subprocess.CalledProcessError):
            gate.run("git", "no-such-command")

    def test_tests_that_fail_end_the_gate(self):
        self.play["status"] = 1
        with self.assertRaises(SystemExit):
            self.judge()

    def test_a_survivor_fails_unless_the_code_says_why(self):
        self.play["outcomes"][1] = self.mutant("MissedMutant", "")
        status, printed = self.judge()
        self.assertEqual(status, 1)
        self.assertIn("- Survived: ", printed)

        code = (self.root / KAR).read_text().replace("b * 2;", "b * 2; // untested: it sounds the same")
        (self.root / KAR).write_text(code)
        status, printed = self.judge()
        self.assertEqual(status, 0, printed)
        self.assertIn("Reason: it sounds the same", printed)

    @unittest.skipUnless(sys.platform == "linux", "other systems refuse the limit")
    def test_a_mutant_cannot_take_all_the_memory(self):
        self.judge()
        limit = (self.root / "target/quality/mutants.out/limit").read_text()
        self.assertEqual(limit, str(6 * 1024**3))

    def test_a_test_that_ran_out_of_memory_kills_its_mutant(self):
        log = "running 12 tests\nmemory allocation of 8 bytes failed\nerror: test failed, to rerun pass `--lib`\n(signal: 6, SIGABRT: process abort signal)\n"
        self.assertEqual(gate.verdict(outcome("CaughtMutant"), log), "killed")

    def test_a_control_that_ran_other_tests_fails(self):
        self.play["outcomes"][0]["log"] = BASELINE_LOG.replace("12 passed", "11 passed")
        status, printed = self.judge()
        self.assertEqual(status, 1)
        self.assertIn("- Control failed: 11 tests of qaraoke_song passed, and 12", printed)

    def test_the_end_of_the_budget_fails_with_a_report(self):
        self.play["sleep"] = 60
        with mock.patch.object(gate, "budget", return_value=2):
            status, printed = self.judge()
        self.assertEqual(status, 1)
        self.assertIn("- The budget of 2 s ran out", printed)
        self.assertIn("{'killed': 1}", printed)

    def test_a_tool_that_breaks_ends_the_gate(self):
        self.play["mutants_status"] = 70
        with self.assertRaises(SystemExit):
            self.judge()

    def test_code_without_mutants_passes(self):
        del self.play["outcomes"][1]
        status, printed = self.judge()
        self.assertEqual(status, 0)
        self.assertIn("nothing to mutate", printed)

    def test_a_change_without_code_still_runs_the_tests(self):
        (self.root / KAR).write_text(OLD)
        self.play["lcov"] = f"SF:{self.root / KAR}\nDA:1,1\nDA:2,1\n"
        status, printed = self.judge()
        self.assertEqual(status, 0)
        self.assertIn("100.0 % of the lines", printed)
        self.assertIn("no code to mutate", printed)

    def test_the_lines_of_a_test_are_not_in_the_number(self):
        (self.root / KAR).write_text(OLD + "\n#[cfg(test)]\nmod tests {\n    fn unused() {}\n}\n")
        self.play["lcov"] = self.without_tests(7)
        status, printed = self.judge()
        self.assertEqual(status, 0, printed)
        self.assertIn("100.0 % of the lines, 0 without", printed)

    def test_a_copy_of_a_function_fails(self):
        body = "".join(f"    let v{n} = old(a) + other(v{n - 1}, {n});\n" for n in range(1, 8))
        first = "pub fn first(a: u8) -> u8 {\n" + body + "    v7\n}\n"
        (self.root / KAR).write_text(OLD + first)
        self.commit()
        (self.root / KAR).write_text(OLD + first + first.replace("first", "second"))
        self.play["lcov"] = f"SF:{self.root / KAR}\n" + "".join(f"DA:{n},1\n" for n in range(1, 24))
        status, printed = self.judge()
        self.assertEqual(status, 1)
        self.assertIn(f"- 1.0: `first` at {KAR}:4 and `second` at {KAR}:14", printed)

    def test_the_command_judges_or_records(self):
        with mock.patch.object(gate, "judge", return_value=1) as judge, mock.patch.object(gate, "record", return_value=0) as record:
            with mock.patch("sys.argv", ["gate.py", "--base", "origin/x", "--mutation"]):
                self.assertEqual(gate.main(), 1)
            judge.assert_called_once_with("origin/x", True, "0/1")
            with mock.patch("sys.argv", ["gate.py", "--mutation", "--shard", "1/3"]):
                self.assertEqual(gate.main(), 1)
            judge.assert_called_with("origin/main", True, "1/3")
            with mock.patch("sys.argv", ["gate.py", "--record", "a", "b"]):
                self.assertEqual(gate.main(), 0)
            record.assert_called_once_with([Path("a"), Path("b")])

    OTHER = "".join(f"    if a == {n} {{\n        return {n};\n    }}\n" for n in range(6))
    OTHER = f"\n#[cfg(windows)]\npub fn other(a: u8) -> u8 {{\n{OTHER}    a\n}}\n"

    def test_code_of_another_system_is_named_and_not_judged(self):
        code = OLD + NEW + self.OTHER
        (self.root / KAR).write_text(code)
        here = self.mutant("CaughtMutant", KILLED_LOG)
        other = self.mutant("MissedMutant", "")
        other["scenario"]["Mutant"] |= {"name": f"{KAR}:14:5: replace other", "span": {"start": {"line": 14, "column": 5}}}
        self.play["outcomes"] = [self.control(), here, other]
        with mock.patch.object(gate, "SYSTEM", {"unix", 'target_os = "linux"'}):
            status, printed = self.judge()
            self.assertEqual(status, 0, printed)
            self.assertIn(f"{KAR}: 22 lines", printed)
            self.assertIn("Mutants: 1, {'killed': 1}", printed)
            numbers = self.record([self.control(), dict(here), dict(other)])
            self.assertEqual(numbers["mutation"], {"score": 100.0, "killed": 1, "survived": 0, "unviable": 0})
            self.assertEqual(numbers["crap"]["functionsOver"], 0)
        # Where the code is compiled, it is judged.
        with mock.patch.object(gate, "SYSTEM", {"windows", 'target_os = "windows"'}):
            status, printed = self.judge()
            self.assertEqual(status, 1)
            self.assertIn("`crate::kar::other`", printed)
            self.assertNotIn("22 lines", printed)

    def test_a_mutant_that_cannot_be_left_out_does_not_count(self):
        tests = "\n#[cfg(all(test, unix))]\nmod tests {\n    fn fake() {}\n}\n"
        here = self.mutant("CaughtMutant", KILLED_LOG)
        for code, line in [(self.OTHER, 14), (tests, 14)]:
            (self.root / KAR).write_text(OLD + NEW + code)
            skipped = self.mutant("MissedMutant", "")
            name = f"{KAR}:{line}:5: delete field a from struct A expression in other"
            skipped["scenario"]["Mutant"] |= {"name": name, "span": {"start": {"line": line, "column": 5}}}
            with mock.patch.object(gate, "SYSTEM", {"unix", 'target_os = "linux"'}):
                self.play["outcomes"] = [self.control(), here, skipped]
                status, printed = self.judge()
                self.assertEqual(status, 0, printed)
                self.assertIn("Mutants: 1, {'killed': 1}", printed)
                self.play["outcomes"] = [self.control(), skipped]
                self.assertIn("nothing to mutate", self.judge()[1])

    def test_a_complex_function_needs_its_tests(self):
        branches = "".join(f"    if a == {n} {{\n        return {n};\n    }}\n" for n in range(6))
        (self.root / KAR).write_text(OLD + "pub fn branches(a: u8) -> u8 {\n" + branches + "    a\n}\n")
        for hits, expected in [(1, 0), (0, 1)]:
            self.play["lcov"] = f"SF:{self.root / KAR}\n" + "".join(f"DA:{n},{hits}\n" for n in range(1, 25))
            status, printed = self.judge()
            self.assertEqual(status, expected, printed)
            self.assertEqual("### Complexity: passed" in printed, hits == 1)

    def test_a_score_of_ten_is_recorded(self):
        branches = "".join(f"    if a == {n} {{\n        return {n};\n    }}\n" for n in range(9))
        (self.root / KAR).write_text("pub fn ten(a: u8) -> u8 {\n" + branches + "    a\n}\n")
        self.play["lcov"] = f"SF:{self.root / KAR}\n" + "".join(f"DA:{n},1\n" for n in range(1, 31))
        crap = self.record([self.control(), self.mutant("CaughtMutant", KILLED_LOG)])["crap"]
        self.assertEqual(crap["functions"], [{"file": KAR, "function": "crate::kar::ten", "crap": 10.0}])

    def record(self, outcomes):
        folder = self.root / "target/mutants.out"
        folder.mkdir(parents=True)
        for number, one in enumerate(outcomes):
            one["log_path"] = f"{number}.log"
            (folder / one["log_path"]).write_text(one["log"])
        (folder / "outcomes.json").write_text(json.dumps({"outcomes": outcomes}))
        (self.root / gate.BASELINE).parent.mkdir()
        (self.bin / "play.json").write_text(json.dumps(self.play))
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(gate.record([folder]), 0)
        return json.loads((self.root / gate.BASELINE).read_text())

    def test_unclear_mutants_are_not_recorded(self):
        with self.assertRaises(SystemExit):
            self.record([self.control(), self.mutant("CaughtMutant", "")])
        self.assertFalse((self.root / gate.BASELINE).exists())

    def test_numbers_without_a_control_are_not_recorded(self):
        with self.assertRaises(SystemExit):
            self.record([self.control() | {"log": ""}, self.mutant("CaughtMutant", KILLED_LOG)])

    def test_the_recorded_numbers_hold_for_the_next_change(self):
        killed = self.mutant("CaughtMutant", KILLED_LOG)
        numbers = self.record([self.control(), killed, dict(killed), self.mutant("MissedMutant", "")])
        self.assertEqual(numbers["coverage"], {"lines": 100.0, "uncovered": 0})
        self.assertEqual(numbers["mutation"], {"score": 66.67, "killed": 2, "survived": 1, "unviable": 0})
        self.assertEqual(numbers["tests"], 15)

        # The same code with a test less.
        self.commit()
        self.play["lcov"] = self.lcov(0)
        status, printed = self.judge()
        self.assertEqual(status, 1)
        self.assertIn("5 lines have no test and no reason, and 0 had neither before", printed)

    def test_the_tests_of_the_app_do_not_count_for_another_crate(self):
        self.play["lcov"] = self.lcov(0)
        self.play["app_lcov"] = self.lcov(1)
        status, printed = self.judge()
        self.assertEqual(status, 1)
        self.assertIn(f"- No test runs {KAR}:6", printed)

    def test_the_app_is_judged_by_its_own_tests(self):
        app = "crates/qaraoke/src/theme.rs"
        (self.root / app).parent.mkdir(parents=True)
        (self.root / app).write_text(OLD)
        self.play["app_tests"] = BASELINE_LOG.replace("qaraoke_song", "qaraoke").replace("render", "log")
        for hits, expected in [(1, 0), (0, 1)]:
            self.git("add", "-N", app)
            self.play["app_lcov"] = f"SF:{self.root / app}\nDA:1,1\nDA:2,{hits}\nend_of_record\n"
            status, printed = self.judge(with_mutation=False)
            self.assertEqual(status, expected, printed)
            self.assertEqual(f"- No test runs {app}:2" in printed, hits == 0)

    def test_a_crate_that_the_old_numbers_do_not_know_is_not_compared(self):
        app = "crates/qaraoke/src/theme.rs"
        (self.root / app).parent.mkdir(parents=True)
        (self.root / app).write_text(OLD)
        with mock.patch.object(gate, "PACKAGES", ["qaraoke-song"]):
            self.record([self.control(), self.mutant("CaughtMutant", KILLED_LOG)])
        self.commit()
        self.play["app_lcov"] = f"SF:{self.root / app}\nDA:1,0\nDA:2,0\nend_of_record\n"
        status, printed = self.judge()
        self.assertEqual(status, 0, printed)
        self.assertIn("2 without a test and without a reason", printed)
        # The crates it does know are still compared.
        self.play["lcov"] = self.without_tests(6)
        status, printed = self.judge()
        self.assertEqual(status, 1)
        self.assertIn("1 lines have no test and no reason, and 0 had neither before", printed)

    def test_the_other_numbers_are_recorded_again_without_mutants(self):
        before = self.record([self.control(), self.mutant("CaughtMutant", KILLED_LOG)])
        self.play["lcov"] = self.lcov(0)
        (self.bin / "play.json").write_text(json.dumps(self.play))
        with contextlib.redirect_stdout(io.StringIO()), mock.patch("sys.argv", ["gate.py", "--record"]):
            self.assertEqual(gate.main(), 0)
        after = json.loads((self.root / gate.BASELINE).read_text())
        self.assertEqual(after["coverage"]["uncovered"], 5)
        self.assertEqual(after["mutation"], before["mutation"])

    def excuse_at_the_base(self):
        """The base has a line that no test runs, with its reason, and its numbers are recorded."""
        code = (self.root / KAR).read_text().replace("b * 2;", "b * 2; // untested: only a real speaker")
        (self.root / KAR).write_text(code)
        self.play["lcov"] = self.without_tests(7)
        numbers = self.record([self.control(), self.mutant("CaughtMutant", KILLED_LOG)])
        self.commit()
        return numbers["coverage"]

    def without_tests(self, *missed):
        lines = "".join(f"DA:{line},{int(line not in missed)}\n" for line in range(1, 10) if line != 4)
        return f"SF:{self.root / KAR}\n{lines}end_of_record\n"

    def test_a_line_that_was_merged_with_its_reason_does_not_stop_the_next_change(self):
        self.assertEqual(self.excuse_at_the_base(), {"lines": 100.0, "uncovered": 0})
        status, printed = self.judge()
        self.assertEqual(status, 0, printed)
        self.assertIn("0 without a test and without a reason", printed)

    def test_a_test_that_goes_away_fails_beside_lines_with_a_reason(self):
        self.excuse_at_the_base()
        # A new line with its reason leaves no room for the line that lost its test.
        code = (self.root / KAR).read_text().replace("a + 1;", "a + 1; // untested: only a real speaker")
        (self.root / KAR).write_text(code)
        self.play["lcov"] = self.without_tests(2, 6, 7)
        status, printed = self.judge()
        self.assertEqual(status, 1)
        self.assertIn("1 lines have no test and no reason, and 0 had neither before", printed)

    def test_a_line_counts_again_when_its_reason_goes_away(self):
        code = (self.root / KAR).read_text().replace("    let c", "    // untested: only a real speaker\n    let c")
        (self.root / KAR).write_text(code)
        self.play["lcov"] = self.without_tests(8)
        self.record([self.control(), self.mutant("CaughtMutant", KILLED_LOG)])
        self.commit()
        # Only the comment goes, so no line of code is changed.
        (self.root / KAR).write_text(OLD + NEW)
        self.play["lcov"] = self.without_tests(7)
        status, printed = self.judge()
        self.assertEqual(status, 1)
        self.assertIn("1 lines have no test and no reason, and 0 had neither before", printed)


if __name__ == "__main__":
    unittest.main()
