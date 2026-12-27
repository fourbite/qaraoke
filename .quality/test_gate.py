"""The decisions of the gate, without cargo, git or the network."""

import unittest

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
    def test_only_the_code_of_the_three_crates_is_judged(self):
        self.assertTrue(gate.in_scope("crates/qaraoke-song/src/kar.rs"))
        self.assertTrue(gate.in_scope("crates/qaraoke-library/src/store/schema.rs"))
        for path in [
            "crates/qaraoke/src/main.rs",
            "crates/qaraoke-song/src/kar/tests.rs",
            "crates/qaraoke-song/src/random_tests.rs",
            "crates/qaraoke-song/src/test_files.rs",
            "crates/qaraoke-engine/tests/render.rs",
            "crates/qaraoke-engine/examples/play.rs",
            "crates/qaraoke-song/Cargo.toml",
        ]:
            self.assertFalse(gate.in_scope(path), path)

    def test_test_items_end_where_their_block_ends(self):
        self.assertEqual(gate.test_lines(SOURCE), {*range(6, 12), *range(16, 19), *range(20, 24)})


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
"""
        )
        self.assertEqual(gate.added_lines(diff), {"crates/x.rs": {3, 4, 20}})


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
        for log in ["", "error: could not execute process", KILLED_LOG + "(signal: 9, SIGKILL: kill)", KILLED_LOG + "No space left on device"]:
            self.assertEqual(gate.verdict(outcome("CaughtMutant"), log), "unknown", log)
        self.assertEqual(gate.verdict(outcome("Timeout"), "Compiling qaraoke-song"), "unknown")

    def test_a_mutant_that_does_not_compile_needs_an_error_in_its_file(self):
        self.assertEqual(gate.verdict(outcome("Unviable"), UNVIABLE_LOG), "unviable")
        self.assertEqual(gate.verdict(outcome("Unviable"), "error: linking with `cc` failed"), "unknown")
        warning = UNVIABLE_LOG.replace("error[E0277]", "warning")
        self.assertEqual(gate.verdict(outcome("Unviable"), warning), "unknown")

    def test_a_survivor_is_a_survivor(self):
        self.assertEqual(gate.verdict(outcome("MissedMutant"), ""), "survived")
        self.assertEqual(gate.verdict(outcome("Failure"), KILLED_LOG), "unknown")

    def test_the_budget_follows_the_change_between_its_limits(self):
        self.assertEqual(gate.budget(1), 5 * 60)
        self.assertEqual(gate.budget(100_000), 30 * 60)
        middle = gate.budget(100)
        self.assertGreater(middle, 5 * 60)
        self.assertLess(middle, gate.budget(101))


if __name__ == "__main__":
    unittest.main()
