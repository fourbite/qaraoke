"""Runs the step of retry.yml with a stand-in for gh, and looks at which runs it starts again.

    python3 .github/test_retry.py

Needs bash and jq.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

WORKFLOW = (Path(__file__).resolve().parent / "workflows/retry.yml").read_text(encoding="utf-8")
STEP = textwrap.dedent(WORKFLOW.split("- run: |\n")[1])
SETTINGS = re.findall(r"^ {6}(\w+): (.*)$", WORKFLOW.split("    env:\n")[1].split("    steps:\n")[0], re.M)

# Answers from a file, and writes down every address that something is posted to.
GH = f"""#!{sys.executable}
import json, os, subprocess, sys
arguments = sys.argv[2:]
if arguments[:2] == ["--method", "POST"]:
    open(os.environ["POSTED"], "a").write(arguments[2] + "\\n")
    sys.exit()
address, _, question = arguments
answers = json.load(open(os.environ["ANSWERS"]))
if address not in answers:
    print('{{"message": "No commit found"}}')
    sys.exit("gh: No commit found (HTTP 422)")
subprocess.run(["jq", "-r", question], input=json.dumps(answers[address]), text=True, check=True)
"""

NO_MACHINE = {"conclusion": "cancelled", "runner_id": 0}
PASSED = {"conclusion": "success", "runner_id": 5}
RUN = "repos/fourbite/qaraoke/actions/runs/7"


def started(branches, branch="fix/1-word", repository="fourbite/qaraoke", jobs=(PASSED, NO_MACHINE)):
    """What the step posts for a run of the commit "ours", when `branches` are the addresses of the last commits."""
    event = {
        "id": 7,
        "run_attempt": 2,
        "head_sha": "ours",
        "head_branch": branch,
        "head_repository": {"full_name": repository} if repository else None,
    }
    github = {"token": "none", "repository": "fourbite/qaraoke", "event": {"workflow_run": event}}

    def value(expression):
        found = {"github": github}
        for name in expression[1].split("."):
            # GitHub gives an empty text for what is not there.
            found = (found or {}).get(name)
        return "" if found is None else str(found)

    answers = {f"{RUN}/attempts/2/jobs?per_page=100": {"jobs": list(jobs)}}
    answers |= {address: {"sha": sha} for address, sha in branches.items()}
    with tempfile.TemporaryDirectory() as place:
        folder = Path(place)
        (folder / "gh").write_text(GH, encoding="utf-8")
        (folder / "gh").chmod(0o755)
        (folder / "answers").write_text(json.dumps(answers), encoding="utf-8")
        (folder / "posted").touch()
        environment = os.environ | {name: re.sub(r"\$\{\{ (\S+) \}\}", value, text) for name, text in SETTINGS}
        environment |= {
            "PATH": f"{folder}{os.pathsep}{os.environ['PATH']}",
            "ANSWERS": str(folder / "answers"),
            "POSTED": str(folder / "posted"),
        }
        # The way GitHub runs a step that names no shell.
        subprocess.run(["bash", "-e", "-c", STEP], env=environment, check=True, capture_output=True)
        return (folder / "posted").read_text(encoding="utf-8").splitlines()


class Retry(unittest.TestCase):
    AGAIN = [f"{RUN}/rerun-failed-jobs"]

    def test_the_newest_commit_starts_again(self):
        self.assertEqual(started({"repos/fourbite/qaraoke/commits/fix%2F1-word": "ours"}), self.AGAIN)

    def test_an_older_commit_does_not(self):
        self.assertEqual(started({"repos/fourbite/qaraoke/commits/fix%2F1-word": "newer"}), [])

    def test_a_branch_that_is_gone_does_not(self):
        self.assertEqual(started({}), [])

    def test_a_fork_has_a_branch_of_its_own(self):
        branches = {"repos/fourbite/qaraoke/commits/main": "newer", "repos/singer/qaraoke/commits/main": "ours"}
        self.assertEqual(started(branches, "main", "singer/qaraoke"), self.AGAIN)
        self.assertEqual(started(branches | {"repos/singer/qaraoke/commits/main": "newer"}, "main", "singer/qaraoke"), [])

    def test_a_fork_that_is_gone_does_not(self):
        self.assertEqual(started({"repos/fourbite/qaraoke/commits/main": "ours"}, "main", None), [])

    def test_a_version_tag_starts_again(self):
        self.assertEqual(started({"repos/fourbite/qaraoke/commits/v0.3.0": "ours"}, "v0.3.0"), self.AGAIN)

    def test_a_name_with_signs_of_an_address(self):
        self.assertEqual(started({"repos/fourbite/qaraoke/commits/fix%2F%231%26%25": "ours"}, "fix/#1&%"), self.AGAIN)

    def test_a_job_that_is_red_for_another_reason_does_not(self):
        newest = {"repos/fourbite/qaraoke/commits/fix%2F1-word": "ours"}
        for other in ({"conclusion": "failure", "runner_id": 5}, {"conclusion": "cancelled", "runner_id": 5}):
            self.assertEqual(started(newest, jobs=(NO_MACHINE, other)), [])
        self.assertEqual(started(newest, jobs=(PASSED,)), [])


unittest.main()
