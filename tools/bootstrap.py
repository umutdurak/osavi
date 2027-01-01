#!/usr/bin/env python3
"""Builds the two ends of the bench: r-sim and the plant of avio-hil.

The bench of tools/hil_qemu.py runs the kernel under QEMU on one side of a
pseudo-terminal and the simulation framework r-sim, flying the plant of
avio-hil, on the other. Neither of the two is part of this repository, so a
fresh checkout has nothing to put on the wire.

This script finds both, clones the ones that are missing next to this checkout,
and builds them. It is idempotent: when the two artifacts are already there it
says so and touches nothing, which is why `make hil` can call it every time.

    python3 tools/bootstrap.py           # clone and build whatever is missing
    python3 tools/bootstrap.py --check   # report only, exit 1 if anything is missing

Keeping the two checkouts next to this one (the default) is what makes the
bench find them without arguments. If they live somewhere else, give
tools/hil_qemu.py the paths instead:

    python3 tools/hil_qemu.py --seconds 60 \\
        --r-sim /path/to/r-sim/target/release/r-sim \\
        --plant-project /path/to/avio-hil
"""

from __future__ import annotations

import argparse
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
HOME = pathlib.Path.home()

R_SIM_URL = "https://github.com/umutdurak/r-sim.git"
AVIO_HIL_URL = "https://github.com/umutdurak/avio-hil.git"


def say(message: str) -> None:
    print(message, flush=True)


def locate(name: str) -> pathlib.Path:
    """The checkout of `name`, or the path to clone it into.

    A sibling of this checkout comes first, because that is where the script
    puts a clone; `~/Code` is the layout the author uses and the one the bench
    fell back to before it knew about siblings.
    """

    candidates = [ROOT.parent / name, HOME / "Code" / name]
    for candidate in candidates:
        if (candidate / "Cargo.toml").exists():
            return candidate
    for candidate in candidates:
        if not candidate.exists():
            return candidate
    raise SystemExit(
        f"{name} is at {candidates[0]} or {candidates[1]}, but neither is a checkout; "
        "move it out of the way, or give tools/hil_qemu.py the path"
    )


def run(command: list[str], cwd: pathlib.Path) -> None:
    try:
        subprocess.run(command, cwd=cwd, check=True)
    except FileNotFoundError:
        raise SystemExit(f"{command[0]} is not on the path")
    except subprocess.CalledProcessError as error:
        raise SystemExit(f"{' '.join(command)} failed with status {error.returncode}")


def ensure(name: str, url: str) -> pathlib.Path:
    project = locate(name)
    if (project / "Cargo.toml").exists():
        return project
    say(f"cloning {url} into {project}")
    project.parent.mkdir(parents=True, exist_ok=True)
    run(["git", "clone", "--depth", "1", url, str(project)], cwd=project.parent)
    return project


def r_sim_binary(project: pathlib.Path) -> pathlib.Path | None:
    # The same order as tools/hil_qemu.py: a release build is the one a bench wants, an older
    # checkout may hold only a debug binary, and either one closes the loop.
    for profile in ("release", "debug"):
        for suffix in ("", ".exe"):
            candidate = project / "target" / profile / f"r-sim{suffix}"
            if candidate.exists():
                return candidate
    return None


def plant_library(project: pathlib.Path) -> pathlib.Path | None:
    for profile in ("release", "debug"):
        for suffix in (".dylib", ".so", ".dll"):
            candidate = project / "target" / profile / f"libplant{suffix}"
            if candidate.exists():
                return candidate
    return None


def report(r_sim: pathlib.Path, project: pathlib.Path, attempted: bool) -> bool:
    binary = r_sim_binary(r_sim)
    library = plant_library(project)
    say("")
    say(f"  r-sim  {binary or r_sim / 'target' / 'release' / 'r-sim'}")
    say(f"  plant  {library or project / 'target' / 'release' / 'libplant'}")
    say("")
    if binary and library:
        say("ready: make hil")
        return True
    if attempted:
        say("the build did not leave both ends where the bench looks for them")
    else:
        say("not ready: tools/bootstrap.py builds what is missing")
    return False


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Clone and build r-sim and the plant of avio-hil for tools/hil_qemu.py."
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="report whether both ends are built, and clone and build nothing",
    )
    args = parser.parse_args()

    r_sim = locate("r-sim")
    project = locate("avio-hil")

    if args.check:
        return 0 if report(r_sim, project, attempted=False) else 1

    r_sim = ensure("r-sim", R_SIM_URL)
    project = ensure("avio-hil", AVIO_HIL_URL)

    if r_sim_binary(r_sim) is None:
        say(f"building r-sim in {r_sim}")
        run(["cargo", "build", "--release"], cwd=r_sim)
    if plant_library(project) is None:
        say(f"building the plant in {project}")
        run(["cargo", "build", "--release", "-p", "plant"], cwd=project)

    return 0 if report(r_sim, project, attempted=True) else 1


if __name__ == "__main__":
    sys.exit(main())
