"""Does what plugins/start-here/README.md says, step by step, with the app that was built here.

    python3 .github/run_stage_page.py target/debug

Git takes the last commit of this checkout for https://github.com/fourbite/qaraoke, so a change tests its own folder. Only
`--try` is left out, because it waits for somebody. The tests of the window have that one.
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# By its whole path: Windows would take the one of its Linux before the one of Git.
BASH = shutil.which("bash") or "bash"
ADDRESS = "https://github.com/fourbite/qaraoke"
# What each command of the page has to say, in this order.
SAYS = {"git clone": "", "--try": None, "--check": "All of it fits", "--pack": "my-stage.qaraoke"}


def main(programs: Path) -> None:
    page = (ROOT / "plugins/start-here/README.md").read_text(encoding="utf-8")
    steps = re.findall(r"```sh\n(.*?)```", page, re.S)
    if len(steps) != len(SAYS) or not all(what in step for what, step in zip(SAYS, steps)):
        sys.exit(f"The page has other steps than this script knows: {steps}")
    environment = os.environ | {
        "GIT_CONFIG_COUNT": "1",
        "GIT_CONFIG_KEY_0": f"url.{ROOT.as_uri()}.insteadOf",
        "GIT_CONFIG_VALUE_0": ADDRESS,
        "PATH": f"{programs.resolve()}{os.pathsep}{os.environ['PATH']}",
    }
    with tempfile.TemporaryDirectory() as start:
        for step, said in zip(steps, SAYS.values()):
            if said is None:
                continue
            command = [BASH, "-euxc", step]
            done = subprocess.run(command, cwd=start, env=environment, stdout=subprocess.PIPE, text=True, encoding="utf-8")
            print(done.stdout)
            if done.returncode or said not in done.stdout:
                sys.exit("This step of the page does something else.")
        if not (Path(start) / "my-stage.qaraoke").is_file():
            sys.exit("The package does not lie beside the folder.")
        # A mistake has to end as one, or nobody can trust a check that passes.
        script = Path(start) / "my-stage/script.js"
        script.write_text(script.read_text(encoding="utf-8").replace('"#e8dcb0"', '"moon"'), encoding="utf-8")
        command = [BASH, "-euxc", "qaraoke --check my-stage"]
        done = subprocess.run(command, cwd=start, env=environment, stdout=subprocess.PIPE, text=True, encoding="utf-8")
        if done.returncode == 0 or "script.js" not in done.stdout:
            sys.exit(f"A colour that is none passes the check:\n{done.stdout}")
    print("The page is right.")


main(Path(sys.argv[1]))
