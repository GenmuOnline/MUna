"""Generate and analyze the editor profiles for the bundled Luau examples."""

import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
PROFILES = {
    "starter": ("examples/welcome.luau",),
    "commands": ("examples/commands.luau",),
    "move": ("examples/move.luau",),
    "post-price": ("examples/post_price.luau",),
    "chat": ("examples/chat.luau",),
    "reset": ("examples/reset.luau", "examples/cumulative.luau"),
}


def main():
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="editor-", dir=target) as temporary:
        staging = Path(temporary)
        for profile, examples in PROFILES.items():
            print(f"Checking {profile} with luau-lsp", flush=True)
            declarations = staging / f"{profile}.d.luau"
            with declarations.open("wb") as output:
                subprocess.run(
                    [
                        "cargo", "run", "--quiet", "--locked",
                        "--example", "declarations", "--", profile,
                    ],
                    cwd=ROOT,
                    stdout=output,
                    check=True,
                )
            if declarations.stat().st_size == 0:
                sys.exit(f"{profile}: no declarations generated")

            analysis = subprocess.run(
                [
                    "luau-lsp", "analyze", "--platform", "standard",
                    "--no-flags-enabled", "--flag=LuauSolverV2=true",
                    "--definitions", f"@muna={declarations}", *examples,
                ],
                cwd=ROOT,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
            )
            print(analysis.stdout, end="", flush=True)
            # The analyzer can exit successfully after emitting lint diagnostics.
            diagnostics = [
                line for line in analysis.stdout.splitlines()
                if line.strip() and not line.startswith("[INFO] ")
            ]
            if analysis.returncode or diagnostics:
                sys.exit(f"{profile}: Luau analysis failed")

        for profile in PROFILES:
            name = f"{profile}.d.luau"
            (staging / name).replace(target / name)


if __name__ == "__main__":
    try:
        main()
    except (OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
