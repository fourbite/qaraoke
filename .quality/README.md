# Quality gate

`gate.py` checks the code that a pull request adds or changes. What was there before never stops a pull
request. It looks at all crates, `qaraoke-song`, `qaraoke-engine`, `qaraoke-library`, `qaraoke-plugins`,
`qaraoke-plugin`, `qaraoke-remote` and the app `qaraoke`, without their tests and examples.

| Check | Fails when | Tool |
|---|---|---|
| Coverage | no test runs a changed line, or a test or a reason went away and leaves more lines without either than before | `cargo-llvm-cov` |
| Complexity | a changed function has a CRAP score of 10 or more. One that had that before may not get worse | [crapper](https://github.com/unclebob/crapper) |
| Duplicates | a pair of functions is alike by 0.8 or more, and it was not there before | [dryer](https://github.com/unclebob/dryer) |
| Mutation | a small mistake is put into a changed line and every test still passes | [cargo-mutants](https://mutants.rs) |

The first three run with each push to a pull request that is not a draft. **Mutation runs once, when the
pull request gets the label `ready-to-merge`.** Its result is only about the commit it ran on. After another
push, take the label off and put it on again.

## When a line cannot be tested

Say why in the code, at the end of the line or in a comment above the statement:

```rust
// untested: only a real speaker can refuse this
```

This speaks for uncovered lines and for mutants that survive there, and the report prints the reason. Keep
it to the smallest statement. Nothing excuses a complex function, a new duplicate, or a mutant without a clear
result.

## The app

- **Its tests run apart.** They run much of the other crates too, but only the tests of a crate count for it.
- **Code of another system is not checked.** The job runs on Ubuntu, which never compiles what is behind
  `#[cfg(windows)]` or `#[cfg(target_os = "macos")]`. What is for Linux is checked like the rest. The report names such changed lines. The tests on macOS and
  Windows in the CI are all there is for them, so keep these parts small.
- **`cfg!(...)` is different.** Both sides are compiled, and Ubuntu runs only one of them. The other one
  needs a reason that says where it is tested, such as `// untested: here, the CI on macOS runs it`.
- **Tests that draw** use Mesa, which needs no graphics card.

## Mutation

- **Only the tests of the same crate count**, so a mistake is found next to where it was made.
- **Control.** `cargo-mutants` works in a copy of the repository. Before the first mutant, the tests run there on
  the unchanged code, and each test program has to pass as many tests as in the coverage run. After that,
  a mutant is *killed* only when its log shows that tests started and then failed or hung, and *unviable* only when
  the compiler reports an error in the mutated file. Everything else has no clear result, and that is a
  failure.
- **More runners for a larger change.** The mutants are shared out to 1 to 32 runners, 16 at a time, by the time they take.
  `PACES` in `gate.py` has a time for each crate, from 15 seconds for a mutant of `qaraoke-song` to 160 for one of the app. 32 runners
  are enough for 360 of the app. `Changed code with mutation` is good only when all of them are.
- **Time budget.** 12 to 60 minutes for each runner, by its number of mutants. When it runs out, the mutants that
  are left have no result, so the check fails, but the report still says what was found. The job itself ends after
  85 minutes, because on a slow machine about 12 pass before the first mutant.
- **Where the times come from.** GitHub's machines are not equally fast, so the budget counts on the slow ones, as
  measured on 30 December 2026 with [five parts of #154](https://github.com/fourbite/qaraoke/actions/runs/52662231839).
  The unchanged code of the app took 365 to 516 seconds to build and 63 to 89 for its tests. GPUI is built once more
  for the second mutant at a time, which took up to 685. After that a mutant of the app took 159 on average on the
  slowest machine. The report names the processor and the time of the first build, so that a slow machine is seen.
  The other crates were [measured on 1 January 2027](https://github.com/fourbite/qaraoke/actions/runs/53095134514), about 30
  mutants of each. They count with a mutant that runs all tests, which takes much longer than the average one: 85 seconds
  in the engine, where most end after 5. When the tests of a crate get much slower, measure again and change `PACES`.
- **6 GB of memory for each process, on Linux.** Some mutants make a test ask for memory without an end. That test then fails
  alone, and does not take the runner with it.
- **An optimized build for the app.** With a mutant of the app, everything but the app itself is optimized. Its tests
  wait for sound and drawing most of the time, and take about a minute that way instead of more than two.
- **Why not mutator**, which is made by the people of the other two tools: it counts a mutant that does not
  compile as killed. In Rust those are many, and they say nothing about the tests.

## The numbers of the whole code

`baseline.json` has the numbers of all crates. The gate reads it from the commit that the pull request
starts from, for the lines without a test and for the scores of old functions. They may only get better. A pull request that
improves them records them again.

Lines with an `untested:` reason are not in the coverage numbers. When the reason goes away, they count again.

## On your own computer

This needs the tools in [action.yml](../.github/actions/quality-tools/action.yml), in the same versions.

```sh
python3 -m unittest discover -s .quality       # the tests of the gate
python3 .quality/gate.py --mutation            # what CI does, against origin/main

# Record the numbers again. This mutates everything, and with the app it takes hours. --shard shares it out to
# more computers, and --record takes all their folders.
cargo mutants -p qaraoke-song -p qaraoke-engine -p qaraoke-library -p qaraoke-plugins -p qaraoke-plugin -p qaraoke-remote -p qaraoke --cargo-arg=--locked --jobs 2 \
  --cargo-arg=--config=profile.dev.opt-level=1 --cargo-arg=--config=profile.dev.package.qaraoke.opt-level=0 --timeout-multiplier 3
python3 .quality/gate.py --record mutants.out

# The same without the mutants: a few minutes, and the old numbers of mutation stay.
python3 .quality/gate.py --record
```

The numbers in `baseline.json` are from Ubuntu, as in CI. Another system can count lines in another way.
