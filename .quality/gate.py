"""Checks the code that a change adds: coverage, complexity, duplication and mutation.

    python .quality/gate.py [--base origin/main] [--mutation [--shard 0/3]]
    python .quality/gate.py [--base origin/main] --plan
    python .quality/gate.py --record [mutants.out ...]

README.md beside this file says what each check wants and why.
"""

import argparse
import json
import math
import os
import platform
import re
import signal
import subprocess
import sys
import tempfile
import time
from collections import Counter
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent.parent
BASELINE = ".quality/baseline.json"
OUTPUT = ROOT / "target/quality"
# crapper looks for the report in this place.
LCOV = ROOT / "target/coverage/rust/lcov.info"

# The crates whose tests run together. Those of the app run a lot of the other crates too, and that must not
# hide what the other crates do not test themselves.
TEST_RUNS = [["qaraoke-song", "qaraoke-engine", "qaraoke-library", "qaraoke-plugins", "qaraoke-plugin", "qaraoke-remote"], ["qaraoke"]]
PACKAGES = [package for packages in TEST_RUNS for package in packages]
CRAP_LIMIT = 10
SIMILARITY = 0.8
MUTANTS_AT_ONCE = 2
# A mutant can make a test ask for memory without an end, and GitHub stops a runner that has none left. A test program
# of the app needs about 1 GB. With this limit it fails alone, so the mutant is killed.
MEMORY_LIMIT = 6 * 1024**3


class Pace(NamedTuple):
    """The seconds before the first mutant, and for one mutant that runs all tests of its crate with another one beside it."""

    before: int
    mutant: int


# On the slow ones of GitHub's runners, as README.md says. A mutant that survives runs all tests, also when it has a
# reason, and a change can have many of those. So this counts with them and not with the average.
PACES = {
    "qaraoke-song": Pace(60, 15),
    "qaraoke-engine": Pace(90, 110),
    # Its tests alone take up to 104 seconds, so two mutants at a time had a result about every 100 seconds (#301).
    "qaraoke-library": Pace(200, 330),
    "qaraoke-plugins": Pace(150, 110),
    "qaraoke-plugin": Pace(60, 15),
    "qaraoke-remote": Pace(60, 15),
    # The first build took up to 516 seconds and its tests 211. GPUI is built again then, for the second mutant at a
    # time, which took up to 685, and the first one goes on alone meanwhile. After that a mutant took up to 336.
    "qaraoke": Pace(30 * 60, 330),
}
# The job in quality.yml has to end later than LONGEST, so that the report is always printed.
# A single mutant that hangs in the library took up to 8 minutes, and about 2 pass before it.
SHORTEST, LONGEST = 12 * 60, 60 * 60
# The mutants of a change are shared out, so that each runner has about this many seconds of them.
SHARD_SECONDS = 15 * 60
# Enough for 320 mutants of the app. quality.yml lets 16 run at once, so the last ones of a very large change wait.
MOST_SHARDS = 32
# The tests of the app mostly wait for the sound and the drawing, so all but the app itself is optimized: about a
# minute instead of more than two. Only mutation gains from it, because the first build takes longer. Many mutants make
# a test wait for what never comes. It gives up after a minute, so three times the usual minute is enough to call
# them hung.
APP_OPTIONS = [
    "--cargo-arg=--config=profile.dev.opt-level=1",
    "--cargo-arg=--config=profile.dev.package.qaraoke.opt-level=0",
    "--timeout-multiplier=3",
]

# What `#[cfg(...)]` can ask about the system. Of these, the ones that are true where the gate runs.
SYSTEM = {
    "linux": {"unix", 'target_os = "linux"'},
    "darwin": {"unix", 'target_os = "macos"'},
    "win32": {"windows", 'target_os = "windows"'},
}[sys.platform]

Lines = dict[str, set[int]]


class Function(NamedTuple):
    path: str
    name: str
    first: int
    last: int
    crap: float


class Pair(NamedTuple):
    """Two functions that look the same, each as path, name, first and last line."""

    score: float
    left: tuple[str, str, int, int]
    right: tuple[str, str, int, int]


# What is judged


def in_scope(path: str) -> bool:
    crate, inside, name = path.partition("/src/")
    if not inside or not name.endswith(".rs") or crate not in {f"crates/{package}" for package in PACKAGES}:
        return False
    return not any(re.fullmatch(r"tests?|test_\w+|\w+_tests?", part) for part in name.removesuffix(".rs").split("/"))


def indent(line: str) -> int:
    return len(line) - len(line.lstrip())


def item_end(source: list[str], start: int) -> int:
    """The last line, from 0, of the item or statement that starts at `start`. Trusts rustfmt's indents."""
    margin = indent(source[start])
    is_open = False
    for number in range(start, len(source)):
        line = source[number].rstrip()
        if re.match(r"\s*(#\[|$)", line):
            continue
        if indent(line) < margin:
            return number - 1
        at_margin = indent(line) == margin
        if at_margin and line.endswith(("{", "(", "[")):
            is_open = True
        elif ends_item(line, at_margin, is_open):
            return number
    return len(source) - 1


def ends_item(line: str, at_margin: bool, is_open: bool) -> bool:
    if is_open:
        return at_margin
    return line.endswith(";") or (at_margin and line.endswith((",", "}")))


def conditional_lines(source: list[str], is_meant: Callable[[str], bool]) -> set[int]:
    """The lines of the items whose `#[cfg(...)]` has a condition that is meant."""
    found: set[int] = set()
    for number, line in enumerate(source):
        condition = re.match(r"\s*#\[cfg\((.*)\)\]", line)
        if condition and is_meant(condition[1]):
            found.update(range(number + 1, item_end(source, number) + 2))
    return found


def test_lines(source: list[str]) -> set[int]:
    return conditional_lines(source, lambda condition: bool(re.match(r"(all\()?test\b", condition)))


def other_system_lines(source: list[str]) -> set[int]:
    """What the compiler skips on this system. No test can run it here, and no tool can say anything about it."""
    return conditional_lines(source, lambda condition: holds(condition) is False)


def holds(condition: str) -> bool | None:
    """Whether a condition of `cfg` is true on this system. None when it asks for something else, such as a feature."""
    if group := re.fullmatch(r"(any|all|not)\((.*)\)", condition):
        parts = [holds(part) for part in split_conditions(group[2])]
        if group[1] == "not":
            return None if parts[0] is None else not parts[0]
        decides = group[1] == "any"
        if decides in parts:
            return decides
        return None if None in parts else not decides
    if re.fullmatch(r'unix|windows|target_os = "\w+"', condition):
        return condition in SYSTEM
    return None


def split_conditions(text: str) -> list[str]:
    parts, depth = [""], 0
    for char in text:
        depth += (char == "(") - (char == ")")
        if char == "," and depth == 0:
            parts.append("")
        else:
            parts[-1] += char
    return [part.strip() for part in parts if part.strip()]


def hidden(root: Path, find: Callable[[list[str]], set[int]]) -> Lines:
    """The lines that `find` finds in each file, and all lines of a file whose `mod` is on such a line."""
    texts = {path: read(path, root) for path in sources(root)}
    found = {path: find(source) for path, source in texts.items()}
    for path, source in texts.items():
        parent = Path(path)
        folder = parent.parent if parent.stem in ("lib", "main", "mod") else parent.with_suffix("")
        for number in sorted(find(source)):
            if module := re.match(r"\s*(?:pub(?:\([^)]*\))? )?mod (\w+);", source[number - 1]):
                inside = (folder / module[1]).as_posix()
                for child in texts:
                    if child == f"{inside}.rs" or child.startswith(f"{inside}/"):
                        found[child] = set(range(1, len(texts[child]) + 1))
    return found


def waivers(source: list[str]) -> dict[int, str]:
    """The lines, from 1, that `// untested: <reason>` speaks for: its own, or the statement below it."""
    found: dict[int, str] = {}
    for number, line in enumerate(source):
        match = re.search(r"//\s*untested:\s*(\S.*)", line)
        if not match:
            continue
        first = last = number
        if line.lstrip().startswith("//"):
            while first < len(source) and source[first].lstrip().startswith("//"):
                first += 1
            if first == len(source):
                continue
            last = item_end(source, first)
        found.update(dict.fromkeys(range(first + 1, last + 2), match[1].strip()))
    return found


class Hunk(NamedTuple):
    removed: int
    first: int
    added: int


def read_hunk(line: str) -> Hunk | None:
    match = re.match(r"@@ -\d+(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", line)
    return match and Hunk(int(match[1] or 1), int(match[2]), int(match[3] or 1))


def added_lines(diff: list[str]) -> Lines:
    """The lines that a diff without context adds, for each file. A hunk that only deletes adds none."""
    found: Lines = {}
    path, left = "", 0
    for line in diff:
        if left > 0 and line[:1] in "+-":
            left -= 1
        elif line.startswith("+++ "):
            path = line.removeprefix("+++ b/").rstrip("\t")
        elif hunk := read_hunk(line):
            left = hunk.removed + hunk.added
            if hunk.added:
                found.setdefault(path, set()).update(range(hunk.first, hunk.first + hunk.added))
    return found


# Coverage


def read_lcov(text: str, root: str) -> dict[str, dict[int, int]]:
    found: dict[str, dict[int, int]] = {}
    hits: dict[int, int] = {}
    for line in text.splitlines():
        if line.startswith("SF:"):
            path = line[3:]
            hits = found.setdefault(path[len(root) + 1 :], {}) if path.startswith(root + "/") else {}
        elif line.startswith("DA:"):
            number, count = line[3:].split(",")[:2]
            hits[int(number)] = max(hits.get(int(number), 0), int(count))
    return found


def uncovered(changed: Lines, hits: dict[str, dict[int, int]]) -> list[tuple[str, int]]:
    return [
        (path, number)
        for path, numbers in sorted(changed.items())
        for number in sorted(numbers)
        if hits.get(path, {}).get(number) == 0
    ]


def coverage_drop(missed: int, before: int | None, named: int) -> list[str]:
    """Tests or reasons that went away leave more lines without one. The changed lines are already `named`."""
    if before is None or missed <= before + named:
        return []
    return [f"{missed} lines have no test and no reason, and {before} had neither before. A test that ran them is gone, or a reason"]


# Complexity


def crap_problems(functions: list[Function], changed: Lines, before: dict[tuple[str, str], float]) -> list[str]:
    found = []
    for function in functions:
        if function.crap < CRAP_LIMIT or not touched(changed, function.path, function.first, function.last):
            continue
        old = before.get((function.path, function.name))
        if old is None:
            found.append(f"`{function.name}` at {function.path}:{function.first} scores {function.crap}, and has to be under {CRAP_LIMIT}")
        elif function.crap > old:
            found.append(f"`{function.name}` at {function.path}:{function.first} scores {function.crap}, and had {old} before")
    return found


def touched(changed: Lines, path: str, first: int, last: int) -> bool:
    return any(first <= number <= last for number in changed.get(path, ()))


# Duplicates


def new_pairs(now: list[Pair], before: list[Pair], changed: Lines) -> list[Pair]:
    known = Counter((pair.left[:2], pair.right[:2]) for pair in before)
    found = []
    # The pairs that the change does not touch are the old ones, so they go first.
    for pair in sorted(now, key=lambda pair: pair_touched(changed, pair)):
        key = (pair.left[:2], pair.right[:2])
        if known[key] > 0:
            known[key] -= 1
        elif pair_touched(changed, pair):
            found.append(pair)
    return found


def pair_touched(changed: Lines, pair: Pair) -> bool:
    return any(touched(changed, path, first, last) for path, _, first, last in (pair.left, pair.right))


# Mutation


def plain(log: str) -> str:
    return re.sub(r"\x1b\[[0-9;]*m", "", log)


def test_counts(log: str) -> dict[str, int]:
    """How many tests passed in each test program, by the name of the program."""
    found: dict[str, int] = {}
    program = None
    for line in plain(log).splitlines():
        # A verbose run names the program alone, between the commands of the compiler.
        if match := re.match(r"\s*Running (?:.*\(|`)(\S+)-[0-9a-f]{16}[)`]$", line):
            program = Path(match[1]).name
        elif line.lstrip().startswith(("Running ", "Doc-tests ")):
            program = None
        elif program and (match := re.match(r"test result: ok\. (\d+) passed", line)):
            found[program] = found.get(program, 0) + int(match[1])
    return found


def control_problem(summary: str, copy: dict[str, int], ours: dict[str, int], packages: set[str]) -> str | None:
    """Why the unchanged code in the copy does not show that its tests ran."""
    if summary != "Success":
        return "the tests do not pass on the unchanged code"
    for program in sorted(package.replace("-", "_") for package in packages):
        if not copy.get(program):
            return f"no test of {program} ran"
    for program, count in copy.items():
        if count != ours.get(program):
            return f"{count} tests of {program} passed, and {ours.get(program)} in the coverage run"
    return None


def verdict(outcome: dict, log: str) -> str:
    """killed, survived or unviable, when the log shows it. Everything else is unknown and never counts as good."""
    log = plain(log)
    if re.search(r"signal: 9|SIGKILL|No space left on device", log):
        return "unknown"
    started = re.search(r"^running [1-9]\d* tests?$", log, re.MULTILINE)
    claim, shown = {
        "MissedMutant": ("survived", True),
        "CaughtMutant": ("killed", started and "error: test failed, to rerun pass" in log),
        "Timeout": ("killed", started),
        "Unviable": ("unviable", compile_error(log, outcome["scenario"]["Mutant"]["file"])),
    }.get(outcome["summary"], ("unknown", False))
    return claim if shown else "unknown"


def compile_error(log: str, path: str) -> bool:
    in_error = False
    for line in log.splitlines():
        if re.match(r"(error|warning)(\[\w+\])?:", line):
            in_error = line.startswith("error")
        elif in_error and line.lstrip().startswith(f"--> {path}:"):
            return True
    return False


def work(packages: list[str]) -> int:
    """The seconds that the mutants of these packages take, without what comes before them."""
    return sum(PACES[package].mutant for package in packages) // MUTANTS_AT_ONCE


def budget(packages: list[str]) -> int:
    before = sum(PACES[package].before for package in set(packages))
    return min(max(before + work(packages), SHORTEST), LONGEST)


def shards(packages: list[str]) -> list[str]:
    """How the mutants are shared out, as cargo-mutants wants to hear it. There is always one, to say the result."""
    count = min(max(math.ceil(work(packages) / SHARD_SECONDS), 1), MOST_SHARDS)
    return [f"{number}/{count}" for number in range(count)]


# The tools


def run(*command: str) -> str:
    """What the command prints. Its messages go to the log, and a failure ends the gate."""
    return subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout


def read(path: str, root: Path | None = None) -> list[str]:
    return ((root or ROOT) / path).read_text(encoding="utf-8").splitlines()


def sources(root: Path) -> list[str]:
    paths = (path.relative_to(root).as_posix() for package in PACKAGES for path in root.glob(f"crates/{package}/src/**/*.rs"))
    return sorted(path for path in paths if in_scope(path))


def skipped_lines(root: Path) -> Lines:
    """What no check looks at: the tests, and the code of other systems."""
    tests, others = hidden(root, test_lines), hidden(root, other_system_lines)
    return {path: tests[path] | others[path] for path in tests}


def without_other_systems() -> list[str]:
    """Keeps cargo-mutants away from code that is not compiled here, where every mutant would survive."""
    return [
        f"--exclude-re=^{re.escape(path)}:({'|'.join(map(str, sorted(numbers)))}):"
        for path, numbers in hidden(ROOT, other_system_lines).items()
        if numbers
    ]


def package_arguments(packages: list[str]) -> list[str]:
    return [argument for package in packages for argument in ("--package", package)]


def measure_coverage() -> dict[str, int]:
    """Runs the tests, writes one report of what each crate tests itself, and says how many tests passed."""
    LCOV.parent.mkdir(parents=True, exist_ok=True)
    tests: dict[str, int] = {}
    records = []
    for packages in TEST_RUNS:
        command = ["cargo", "llvm-cov", "--locked", *package_arguments(packages), "--lcov", "--output-path", str(LCOV)]
        done = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        print(done.stdout, flush=True)
        if done.returncode:
            sys.exit("The tests failed.")
        tests |= test_counts(done.stdout)
        records += own_records(LCOV.read_text(encoding="utf-8"), packages)
    LCOV.write_text("".join(records), encoding="utf-8")
    return tests


def own_records(report: str, packages: list[str]) -> list[str]:
    folders = tuple(f"SF:{ROOT}/crates/{package}/" for package in packages)
    return [f"{record}end_of_record\n" for record in report.split("end_of_record\n") if record.startswith(folders)]


def score_functions(paths: list[str]) -> list[Function]:
    from crapper.coverage import load_bundle
    from crapper.crap import crap_score
    from crapper.languages import functions_in_file

    bundle = load_bundle(ROOT)
    bundle.bind_sources(paths)
    skipped = skipped_lines(ROOT)
    found = []
    for path in paths:
        source = read(path)
        for function in functions_in_file("rust", "\n".join(source) + "\n", path, str(ROOT)):
            if function.start_line not in skipped[path]:
                name = f"{function.namespace}::{function.name}"
                crap = crap_score(function.complexity, bundle.percent_for(function) or 0.0)
                found.append(Function(path, name, function.start_line, function.end_line, round(crap, 2)))
    return found


def find_pairs(root: Path) -> list[Pair]:
    from dryer.scan import find_duplicates, scan_files

    entries, warnings = scan_files([root / path for path in sources(root)], root, 4, 20)
    if warnings:
        sys.exit(f"dryer could not read everything: {warnings}")
    texts = {path: read(path, root) for path in sources(root)}
    skipped = skipped_lines(root)

    def side(span) -> tuple[str, str, int, int]:
        head = "\n".join(texts[span.file][span.start_line - 1 : span.end_line])
        name = re.search(r"\bfn (\w+)", head)
        return span.file, name[1] if name else head, span.start_line, span.end_line

    entries = [entry for entry in entries if entry.start_line not in skipped[entry.file]]
    return [Pair(round(one.score, 2), side(one.left), side(one.right)) for one in find_duplicates(entries, SIMILARITY)]


def pairs_before(base: str) -> list[Pair]:
    with tempfile.TemporaryDirectory() as folder:
        archive = subprocess.run(["git", "archive", base, "crates"], cwd=ROOT, check=True, stdout=subprocess.PIPE)
        subprocess.run(["tar", "-x", "-C", folder], input=archive.stdout, check=True)
        return find_pairs(Path(folder).resolve())


class Recorded(NamedTuple):
    crates: list[str] = []
    uncovered: int | None = None
    crap: dict[tuple[str, str], float] = {}


def recorded(base: str) -> Recorded:
    """The old numbers, from the base, so that a change cannot raise its own limits."""
    done = subprocess.run(["git", "show", f"{base}:{BASELINE}"], cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    if done.returncode:
        return Recorded()
    numbers = json.loads(done.stdout)
    scores = {(one["file"], one["function"]): one["crap"] for one in numbers["crap"]["functions"]}
    return Recorded(numbers["crates"], numbers["coverage"]["uncovered"], scores)


def list_mutants(diff: Path, shard: str) -> list[dict]:
    mutants = json.loads(run("cargo", "mutants", "--list", "--json", *chosen_mutants(diff, shard)) or "[]")
    skipped = skipped_lines(ROOT)
    return [mutant for mutant in mutants if is_judged(mutant, skipped)]


def is_judged(mutant: dict, skipped: Lines) -> bool:
    """Whether a check looks at the line. cargo-mutants cannot leave out all others itself: version 27.1 does not ask
    --exclude-re about the fields of a struct, and takes `cfg(all(test, unix))` for code that is not a test."""
    return mutant["span"]["start"]["line"] not in skipped.get(mutant["file"], ())


def chosen_mutants(diff: Path, shard: str) -> list[str]:
    # In turns, so that no runner gets all the slow ones.
    share = ["--shard", shard, "--sharding", "round-robin"]
    return ["--in-diff", str(diff), *package_arguments(PACKAGES), *without_other_systems(), *share]


def limit_memory() -> None:
    # macOS refuses the limit, and Windows has no such module.
    if sys.platform != "linux":
        return
    import resource

    resource.setrlimit(resource.RLIMIT_DATA, (MEMORY_LIMIT, MEMORY_LIMIT))


def mutate(diff: Path, shard: str, packages: list[str], seconds: int) -> bool:
    """Runs cargo-mutants, and says whether it came to its end in time."""
    command = [
        *("cargo", "mutants", *chosen_mutants(diff, shard), "--cargo-arg=--locked", *(APP_OPTIONS if "qaraoke" in packages else [])),
        *("--jobs", str(MUTANTS_AT_ONCE), "--no-shuffle", "--colors", "never", "--output", str(OUTPUT)),
    ]
    with subprocess.Popen(command, cwd=ROOT, start_new_session=True, preexec_fn=limit_memory) as process:
        try:
            status = process.wait(seconds)
        except subprocess.TimeoutExpired:
            for signum in (signal.SIGINT, signal.SIGKILL):
                os.killpg(process.pid, signum)
                try:
                    process.wait(15)
                    break
                except subprocess.TimeoutExpired:
                    pass
            return False
    # 2 is a survivor, 3 a timeout and 4 a control that failed. The outcomes say which.
    if status not in (0, 2, 3, 4):
        sys.exit(f"cargo-mutants stopped with {status}")
    return True


class Mutant(NamedTuple):
    name: str
    path: str
    line: int
    verdict: str


class Mutation(NamedTuple):
    summary: str
    tests: dict[str, int]
    # The seconds that the unchanged code took, for the build and for the tests.
    took: dict[str, float]
    mutants: list[Mutant]


def read_mutation(folder: Path) -> Mutation:
    summary, tests, took, mutants = "Missing", {}, {}, []
    skipped = skipped_lines(ROOT)
    for outcome in json.loads((folder / "outcomes.json").read_text())["outcomes"]:
        log = (folder / outcome["log_path"]).read_text(encoding="utf-8", errors="replace")
        if outcome["scenario"] == "Baseline":
            summary, tests = outcome["summary"], test_counts(log)
            took = {phase["phase"].lower(): phase["duration"] for phase in outcome["phase_results"]}
        elif is_judged(mutant := outcome["scenario"]["Mutant"], skipped):
            mutants.append(Mutant(mutant["name"], mutant["file"], mutant["span"]["start"]["line"], verdict(outcome, log)))
    return Mutation(summary, tests, took, mutants)


def processor() -> str:
    """The name of the processor, because GitHub's machines are not equally fast."""
    # Only Linux has this file.
    info = Path("/proc/cpuinfo")
    name = re.search(r"^model name\s*: (.+)$", info.read_text(), re.M) if info.exists() else None
    return name[1] if name else platform.machine()


# The report


class Report:
    def __init__(self) -> None:
        self.failed = False

    def say(self, text: str) -> None:
        print(text, flush=True)
        if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
            with open(summary, "a", encoding="utf-8") as file:
                file.write(text + "\n")

    def check(self, name: str, problems: list[str], detail: str) -> None:
        self.failed |= bool(problems)
        self.say(f"\n### {name}: {'FAILED' if problems else 'passed'}\n\n{detail}\n")
        for problem in problems:
            self.say(f"- {problem}")


def excuse(report: Report, found: list[tuple[str, int, str]]) -> list[str]:
    """Leaves out what a comment in the code gives a reason for, and prints the reason."""
    problems = []
    for path, line, text in found:
        if reason := waivers(read(path)).get(line):
            report.say(f"- waived: {text}. Reason: {reason}")
        else:
            problems.append(text)
    return problems


def write_diff(base: str) -> Path:
    OUTPUT.mkdir(parents=True, exist_ok=True)
    diff = OUTPUT / "change.diff"
    diff.write_text(run("git", "diff", "--no-ext-diff", "--diff-filter=d", base, "--", *sources(ROOT)), encoding="utf-8")
    return diff


def judge_mutation(report: Report, base: str, tests: dict[str, int], shard: str) -> None:
    diff = write_diff(base)
    listed = list_mutants(diff, shard)
    if not listed:
        report.check("Mutation", [], "The changed lines have nothing to mutate.")
        return

    packages = [mutant["package"] for mutant in listed]
    seconds, start = budget(packages), time.monotonic()
    in_time = mutate(diff, shard, packages, seconds)
    took = time.monotonic() - start
    result = read_mutation(OUTPUT / "mutants.out")
    counts = Counter(mutant.verdict for mutant in result.mutants)
    report.say(f"\nMutants: {len(listed)}, {dict(counts)}, in {took:.0f} s of {seconds} s.")
    unchanged = ", ".join(f"{phase} {duration:.0f} s" for phase, duration in result.took.items())
    report.say(f"Machine: {processor()}. Unchanged code: {unchanged or 'no result'}.")

    control = control_problem(result.summary, result.tests, tests, set(packages))
    report.say(f"Control: {control or f'the unchanged copy passes the same tests as the coverage run, {result.tests}'}.")
    problems = [f"Control failed: {control}"] if control else []
    if not in_time:
        problems.append(f"The budget of {seconds} s ran out. Split the change, or make its tests faster")
    problems += unclear(result.mutants, len(listed))
    survivors = [(mutant.path, mutant.line, f"Survived: {mutant.name}") for mutant in result.mutants if mutant.verdict == "survived"]
    report.check("Mutation", problems + excuse(report, survivors), "No mutant of a changed line may survive.")


def unclear(mutants: list[Mutant], listed: int) -> list[str]:
    missing = [f"{listed - len(mutants)} mutants have no result"] if len(mutants) < listed else []
    return missing + [f"No clear verdict: {mutant.name}" for mutant in mutants if mutant.verdict == "unknown"]


def changed_lines(base: str) -> tuple[Lines, Lines]:
    """The added lines to judge, and the ones that only another system compiles."""
    diff = run("git", "-c", "core.quotePath=false", "diff", "--no-ext-diff", "-U0", base, "--", "crates")
    added = {path: lines for path, lines in added_lines(diff.splitlines()).items() if in_scope(path)}
    tests, others = hidden(ROOT, test_lines), hidden(ROOT, other_system_lines)
    judged = {path: lines - tests[path] - others[path] for path, lines in added.items()}
    elsewhere = {path: lines & others[path] - tests[path] for path, lines in added.items()}
    return tuple({path: lines for path, lines in part.items() if lines} for part in (judged, elsewhere))


def plan(base: str) -> int:
    """Says how many runners the mutants of this change need, for the matrix in quality.yml."""
    base = merge_base(base)
    packages = [mutant["package"] for mutant in list_mutants(write_diff(base), "0/1")] if changed_lines(base)[0] else []
    print(f"shards={json.dumps(shards(packages))}")
    return 0


def merge_base(base: str) -> str:
    return run("git", "merge-base", base, "HEAD").strip()


def judge(base: str, with_mutation: bool, shard: str = "0/1") -> int:
    report = Report()
    base = merge_base(base)
    changed, elsewhere = changed_lines(base)
    before = recorded(base)

    tests = measure_coverage()
    hits = read_lcov(LCOV.read_text(encoding="utf-8"), str(ROOT))
    missing = [(path, line, f"No test runs {path}:{line}") for path, line in uncovered(changed, hits)]
    problems = excuse(report, missing)
    percent, missed = coverage(hits, PACKAGES)
    # A crate that the old numbers do not know yet cannot have become worse.
    comparable = missed if before.uncovered is None else coverage(hits, before.crates)[1]
    problems += coverage_drop(comparable, before.uncovered, len(problems))
    report.check("Coverage", problems, f"All crates: {percent} % of the lines, {missed} without a test and without a reason.")

    if elsewhere:
        report.say("\n### Not checked: code of another system\n\nIt is not compiled here. Only its own tests on that system speak for it.\n")
        for path, numbers in sorted(elsewhere.items()):
            report.say(f"- {path}: {len(numbers)} lines, from line {min(numbers)}")

    crap = crap_problems(score_functions(sorted(changed)), changed, before.crap)
    report.check("Complexity", crap, f"The CRAP score of a changed function is under {CRAP_LIMIT}, or no worse than before.")

    pairs = [
        f"{pair.score}: `{pair.left[1]}` at {pair.left[0]}:{pair.left[2]} and `{pair.right[1]}` at {pair.right[0]}:{pair.right[2]}"
        for pair in new_pairs(find_pairs(ROOT), pairs_before(base), changed)
    ]
    report.check("Duplicates", pairs, f"No new pair of functions is alike by {SIMILARITY} or more.")

    if not with_mutation:
        report.say("\n### Mutation: not run yet. It runs when the pull request gets the label `ready-to-merge`")
    elif not changed:
        report.check("Mutation", [], "The change adds no code to mutate.")
    elif report.failed:
        report.say("\n### Mutation: not run, because a check before it failed")
    else:
        judge_mutation(report, base, tests, shard)
    return int(report.failed)


def coverage(hits: dict[str, dict[int, int]], packages: list[str]) -> tuple[float, int]:
    """The covered lines of the crates in percent, and the number of lines that no test runs. Lines with a reason are left out of
    both, because a later change has no excuse for lines that it did not touch."""
    skipped = skipped_lines(ROOT)
    counts = []
    for path in sources(ROOT):
        if path.split("/")[1] not in packages:
            continue
        left_out = skipped[path] | waivers(read(path)).keys()
        counts += [count for line, count in hits.get(path, {}).items() if line not in left_out]
    missed = counts.count(0)
    return round(100 * (1 - missed / len(counts)), 2), missed


def score_mutants(folders: list[Path], tests: dict[str, int]) -> dict[str, float]:
    counts: Counter = Counter()
    for folder in folders:
        result = read_mutation(folder)
        packages = {mutant.path.split("/")[1] for mutant in result.mutants}
        if problem := control_problem(result.summary, result.tests, tests, packages):
            sys.exit(f"Control failed in {folder}: {problem}")
        counts.update(mutant.verdict for mutant in result.mutants)
    if counts["unknown"]:
        sys.exit(f"{counts['unknown']} mutants have no clear verdict")
    score = round(100 * counts["killed"] / (counts["killed"] + counts["survived"]), 2)
    return {"score": score, **{name: counts[name] for name in ("killed", "survived", "unviable")}}


def record(folders: list[Path]) -> int:
    """Writes baseline.json, from a new coverage run and the outcomes of `cargo mutants` over all crates. Without
    outcomes the old numbers of mutation stay."""
    tests = measure_coverage()
    mutation = score_mutants(folders, tests) if folders else json.loads((ROOT / BASELINE).read_text(encoding="utf-8"))["mutation"]
    hits = read_lcov(LCOV.read_text(encoding="utf-8"), str(ROOT))
    percent, missed = coverage(hits, PACKAGES)
    over = [one for one in score_functions(sources(ROOT)) if one.crap >= CRAP_LIMIT]
    pairs = find_pairs(ROOT)
    baseline = {
        "commit": run("git", "rev-parse", "HEAD").strip(),
        "crates": PACKAGES,
        "tests": sum(tests.values()),
        "coverage": {"lines": percent, "uncovered": missed},
        "crap": {
            "limit": CRAP_LIMIT,
            "functionsOver": len(over),
            "functions": [{"file": one.path, "function": one.name, "crap": one.crap} for one in over],
        },
        "duplicates": {
            "similarity": SIMILARITY,
            "pairs": [{"score": one.score, "left": one.left[:2], "right": one.right[:2]} for one in pairs],
        },
        "mutation": mutation,
    }
    (ROOT / BASELINE).write_text(json.dumps(baseline, indent=2) + "\n", encoding="utf-8")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--base", default="origin/main")
    parser.add_argument("--mutation", action="store_true", help="also mutate the changed lines")
    parser.add_argument("--shard", default="0/1", metavar="K/N", help="only this share of the mutants")
    parser.add_argument("--plan", action="store_true", help="say how many shares the mutants need")
    parser.add_argument("--record", nargs="*", type=Path, metavar="FOLDER")
    options = parser.parse_args()
    if options.record is not None:
        return record(options.record)
    if options.plan:
        return plan(options.base)
    return judge(options.base, options.mutation, options.shard)


if __name__ == "__main__":
    sys.exit(main())
