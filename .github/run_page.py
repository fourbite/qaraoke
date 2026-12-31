"""Does what "Make a reader" in docs/plugins.md says, in an empty folder, and compares what is printed.

    python3 .github/run_page.py

Git takes the last commit of this checkout for https://github.com/fourbite/qaraoke, so a change tests its own kit. Nothing
of that stays in the settings of Git.
"""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ADDRESS = "https://github.com/fourbite/qaraoke"
# These differ from one computer and compiler to the next.
NUMBERS = re.compile(r"^(Steps|Memory|Time): .*\n", re.M)


def main() -> None:
    page = (ROOT / "docs/plugins.md").read_text(encoding="utf-8")
    section = page.split("\n## Make a reader\n")[1].split("\n## ")[0].split("\n### ")[0]
    blocks = re.findall(r"(?:<!-- (\w+)(?:: (\S+))? -->\n)?```(\w+)\n(.*?)```", section, re.S)
    kinds = [mark or language for mark, _, language, _ in blocks]
    if kinds != ["sh", "append", "write", "write", "sh", "output"]:
        sys.exit(f"The page has other steps than this script knows: {kinds}")

    environment = os.environ | {
        "GIT_CONFIG_COUNT": "1",
        "GIT_CONFIG_KEY_0": f"url.{ROOT.as_uri()}.insteadOf",
        "GIT_CONFIG_VALUE_0": ADDRESS,
        # What Cargo has built in does not read these settings.
        "CARGO_NET_GIT_FETCH_WITH_CLI": "true",
    }
    with tempfile.TemporaryDirectory() as start:
        folder, printed = Path(start), ""
        for kind, (_, name, _, text) in zip(kinds, blocks):
            if kind == "sh":
                # The last line is the folder that the commands went to.
                command = ["bash", "-euxc", f"{text}\npwd"]
                done = subprocess.run(command, cwd=folder, env=environment, stdout=subprocess.PIPE, text=True, encoding="utf-8")
                if done.returncode:
                    sys.exit(f"{done.stdout}\nThe commands of the page failed.")
                printed, _, place = done.stdout.removesuffix("\n").rpartition("\n")
                folder = Path(place)
            elif kind == "output":
                compare(printed, text)
            else:
                with open(folder / name, "a" if kind == "append" else "w", encoding="utf-8") as file:
                    file.write(text)
        # Without this, a change could test the kit that is public already.
        commit = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
        if f"{ADDRESS}#{commit}" not in (folder / "Cargo.lock").read_text(encoding="utf-8"):
            sys.exit("The reader was not made with the kit of this commit.")
    print("The page is right.")


def compare(printed: str, page: str) -> None:
    print(printed)
    for name in ("Steps", "Memory", "Time"):
        if not re.search(rf"^{name}: ", printed, re.M):
            sys.exit(f"The try-out does not say: {name}")
    if NUMBERS.sub("", printed + "\n") != NUMBERS.sub("", page):
        sys.exit("The page shows something else.")


main()
