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
    "vault-fee": ("examples/vault_fee.luau",),
    "death-zen-loss": ("examples/death_zen_loss.luau",),
    "death-zen-vaults": (
        "examples/death_zen_loss.luau",
        "examples/death_zen_two_vaults.luau",
        "examples/death_zen_selected_vault.luau",
    ),
    "monster-experience": (
        "examples/monster_experience.luau",
        "examples/monster_experience_classes.luau",
    ),
    "stat-points": ("examples/stat_points.luau",),
    "chat": ("examples/chat.luau",),
    "rewards": (
        "examples/reward-ancient.luau",
        "examples/reward-excellent.luau",
        "examples/reward-fixed.luau",
    ),
    "boxes": ("examples/kundun-event.luau",),
    "reset": ("examples/reset.luau", "examples/cumulative.luau"),
}


def analyze(declarations, scripts):
    result = subprocess.run(
        [
            "luau-lsp", "analyze", "--platform", "standard",
            "--no-flags-enabled", "--flag=LuauSolverV2=true",
            "--definitions", f"@muna={declarations}", *scripts,
        ],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    print(result.stdout, end="", flush=True)
    # The analyzer can exit successfully after emitting lint diagnostics.
    return result.returncode, [
        line for line in result.stdout.splitlines()
        if line.strip() and not line.startswith("[INFO] ")
    ]


def check_chat_tokens(declarations):
    script = "tests/editor/chat-tokens.luau"
    expected = {
        2: "Key '__channel' not found in external type 'ChatChannel'",
        3: "Key '__color' not found in external type 'ChatColor'",
        4: "Expected this to be 'ChatChannel', but got 'ChatColor'",
        6: "Expected this to be 'ChatColor', but got 'ChatChannel'",
    }
    print("Checking chat token rejections with luau-lsp", flush=True)
    status, diagnostics = analyze(declarations, (script,))
    if status != 1 or len(diagnostics) != len(expected) or not all(
        any(
            diagnostic.startswith(f"{script}({line},")
            and diagnostic.endswith(f"TypeError: {message}")
            for diagnostic in diagnostics
        )
        for line, message in expected.items()
    ):
        sys.exit("chat: unexpected token rejection diagnostics")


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

            status, diagnostics = analyze(declarations, examples)
            if status or diagnostics:
                sys.exit(f"{profile}: Luau analysis failed")
            if profile == "chat":
                check_chat_tokens(declarations)

        for profile in PROFILES:
            name = f"{profile}.d.luau"
            (staging / name).replace(target / name)


if __name__ == "__main__":
    try:
        main()
    except (OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
