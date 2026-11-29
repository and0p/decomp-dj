#!/usr/bin/env python3
"""Builds and checks the cores in connectors/cores.toml: for each, its connector's build.sh,
the example's ROM, and a replay of the example from power-on with every hash compared.

  scripts/cores.py list                 the cores and their examples
  scripts/cores.py run [CORE...]        build what is missing, then check (default: every core
                                        with an example)
  scripts/cores.py build CORE           run the connector's build.sh
  scripts/cores.py rom CORE             build the example's ROM
  scripts/cores.py check CORE           replay the example and check the connector's flags
  scripts/cores.py deps CORE            install the packages the core and its ROM need
                                        (apt on Linux, Homebrew on macOS, pacman in MSYS2
                                        on Windows, pip)
  scripts/cores.py deps --bundled       the same for every core a release's ZIP carries
  scripts/cores.py bundle [--build]     the cores a release's ZIP carries, one per line as
                                        `name library build-id`; --build builds the
                                        ones that are missing first
  scripts/cores.py sources DIR          write each of those cores' source into DIR, as
                                        its build.sh --source does
  scripts/cores.py matrix [--event E] [--base SHA]
                                        the job matrix for CI, as `matrix=<json>`

`dj` is $DJ, else target/release/dj. Needs Python 3.11 or later. On Windows, run it in
MSYS2's MINGW64 shell with that shell's Python (mingw-w64-x86_64-python).
"""
import argparse
import json
import os
import platform
import shlex
import shutil
import subprocess
import sys
import tomllib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MANIFEST = os.path.join(ROOT, "connectors", "cores.toml")
# A system's name in the manifest, the runner CI uses for it, and the name CI shows.
SYSTEMS = {
    "linux": ("ubuntu-22.04", "linux-x86_64"),
    "macos": ("macos-15", "macos-arm64"),
    "windows": ("windows-2022", "windows-x86_64"),
}
# Windows: a core is built with MinGW in MSYS2, so CI runs a job's steps in that shell.
SHELLS = {"windows": "msys2 {0}"}
# Not yet seen to pass on the runners: a failure there is reported but doesn't fail the run.
UNPROVEN = {"windows"}
# A change to one of these is a change to every core's check.
SHARED = ("connectors/cores.toml", "connectors/build-core.sh", "scripts/cores.py", ".github/workflows/ci.yml", "include/")


def cores():
    with open(MANIFEST, "rb") as f:
        out = tomllib.load(f).get("core", [])
    for c in out:
        for key in ("name", "library"):
            if key not in c:
                sys.exit(f"{MANIFEST}: a [[core]] has no `{key}`")
        if "example" in c and not ("rom" in c and "build_rom" in c):
            sys.exit(f"{MANIFEST}: {c['name']} has an example but no `rom` or `build_rom`")
        for s in c.get("systems", []) + c.get("push", []):
            if s not in SYSTEMS:
                sys.exit(f"{MANIFEST}: {c['name']} names the system `{s}` (known: {', '.join(SYSTEMS)})")
    return out


def core(name):
    for c in cores():
        if c["name"] == name:
            return c
    sys.exit(f"no core `{name}` in {MANIFEST} (scripts/cores.py list)")


def here():
    return {"Linux": "linux", "Darwin": "macos", "Windows": "windows"}.get(platform.system(), "")


def bash():
    """bash, by its full path: the one first on PATH. (Windows looks in its own folders
    before PATH for a bare name, and finds WSL's bash there.)"""
    return shutil.which("bash") or "bash"


def script(c):
    """The connector's build.sh, with `/` on every system: the script finds its folder
    from its own path."""
    return f"connectors/{c['name']}/build.sh"


def posix(path):
    """A path as bash takes it on every system."""
    return path.replace(os.sep, "/")


def dj():
    exe = os.environ.get("DJ") or os.path.join(ROOT, "target", "release", "dj")
    if not os.path.exists(exe) and not os.path.exists(exe + ".exe"):
        sys.exit(f"{exe} isn't built: cargo build --release -p dj-cli (or set DJ)")
    return exe


def library(c):
    """The core's path without its suffix, which is how dj takes it."""
    return os.path.join(ROOT, "build", "cores", c["library"])


def built(c):
    return any(os.path.exists(library(c) + s) for s in (".so", ".dylib", ".dll"))


def example(c):
    return os.path.join(ROOT, "examples", c["example"])


def rom(c):
    return os.path.join(example(c), c["rom"])


def run(cmd, cwd=ROOT):
    print("+ " + (cmd if isinstance(cmd, str) else shlex.join(cmd)), flush=True)
    # A command given as one string is a line of shell: bash's, on every system.
    code = subprocess.run([bash(), "-c", cmd] if isinstance(cmd, str) else cmd, cwd=cwd).returncode
    if code != 0:
        sys.exit(code)


def build(c):
    run([bash(), script(c)])
    if not built(c):
        sys.exit(f"connectors/{c['name']}/build.sh didn't make build/cores/{c['library']}")


def build_id(c):
    res = subprocess.run([bash(), script(c), "--id"], cwd=ROOT, capture_output=True, text=True)
    if res.returncode != 0:
        sys.exit(f"connectors/{c['name']}/build.sh --id: {res.stderr.strip()}")
    return res.stdout.strip()


def bundled():
    return [c for c in cores() if c.get("bundle", True)]


def build_rom(c):
    run(c["build_rom"], cwd=example(c))
    if not os.path.exists(rom(c)):
        sys.exit(f"`{c['build_rom']}` didn't make {rom(c)}")


def check(c):
    if "example" not in c:
        print(f"{c['name']}: no example to replay; built only")
        return
    exe = dj()
    # Every recorded hash, from power-on: fails if a segment plays differently here.
    run([exe, "-C", example(c), "check", "--from-power-on", "--strict", "--rom", rom(c), "--core", library(c)])
    # The flags the connector set while that played, against the decoder.
    run([exe, "-C", example(c), "connector-check"])
    if here() == "windows" and c.get("after"):
        # Thwaite's decomp draws with OpenGL, and a runner with no GPU has only Windows'
        # own OpenGL 1.1 (no Mesa is installed there yet).
        print(f"{c['name']}: the checks after the replay aren't run on Windows yet")
        return
    for cmd in c.get("after", []):
        run(cmd.format(dj=shlex.quote(posix(exe)), rom=shlex.quote(posix(rom(c))), core=shlex.quote(posix(library(c)))))


def deps(c):
    system = here()
    if system == "linux" and c.get("apt"):
        run(["sudo", "apt-get", "update", "-qq"])
        run(["sudo", "apt-get", "install", "-y", "-qq", *c["apt"]])
    if system == "macos" and c.get("brew"):
        run(["brew", "install", "--quiet", *c["brew"]])
    if system == "windows":
        # MSYS2's Python takes its packages from pacman, not pip.
        wanted = c.get("pacman", []) + [f"mingw-w64-x86_64-python-{p}" for p in c.get("pip", [])]
        if wanted:
            run(["pacman", "-S", "--noconfirm", "--needed", *wanted])
    elif c.get("pip"):
        run([sys.executable, "-m", "pip", "install", "--quiet", *c["pip"]])


def changed_files(base):
    """Files changed since `base`. None when that can't be told (so: assume everything)."""
    if not base or set(base) == {"0"}:
        return None
    res = subprocess.run(["git", "diff", "--name-only", base, "HEAD"], cwd=ROOT, capture_output=True, text=True)
    return res.stdout.split("\n") if res.returncode == 0 else None


def matrix(event, base):
    """One job per core and system. Linux (a core's `push` systems) on every push; every
    system of a core when it or its example changed; everything, built anew with no cache, on
    the weekly run and a run started by hand."""
    everything = event in ("schedule", "workflow_dispatch")
    files = None if everything else changed_files(base)
    jobs = []
    for c in cores():
        systems = c.get("systems", list(SYSTEMS))
        mine = [f"connectors/{c['name']}/"] + ([f"examples/{c['example']}/"] if "example" in c else [])
        on_push = [s for s in c.get("push", ["linux"]) if s in systems]
        # (When the change isn't known, a first push or a shallow clone: the push systems.)
        touched = files is not None and any(f.startswith(p) for f in files for p in (*mine, *SHARED))
        wanted = systems if everything or touched else on_push
        for s in wanted:
            runner, shown = SYSTEMS[s]
            jobs.append({
                "core": c["name"],
                "library": c["library"],
                "example": c.get("example", ""),
                "os": runner,
                "system": shown,
                "fresh": everything,
                "shell": SHELLS.get(s, "bash"),
                "experimental": bool(c.get("experimental", False)) or s in UNPROVEN,
            })
    return {"include": jobs}


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("list")
    r = sub.add_parser("run")
    r.add_argument("cores", nargs="*")
    for name in ("build", "rom", "check"):
        sub.add_parser(name).add_argument("core")
    d = sub.add_parser("deps")
    d.add_argument("core", nargs="?")
    d.add_argument("--bundled", action="store_true")
    sub.add_parser("bundle").add_argument("--build", action="store_true")
    sub.add_parser("sources").add_argument("dir")
    m = sub.add_parser("matrix")
    m.add_argument("--event", default="push")
    m.add_argument("--base", default="")
    a = p.parse_args()

    if a.cmd == "list":
        for c in cores():
            state = "built" if built(c) else "not built"
            print(f"{c['name']:<18} {c.get('example', '(no example)'):<14} {state}")
    elif a.cmd == "run":
        chosen = [core(n) for n in a.cores] or [c for c in cores() if "example" in c]
        for c in chosen:
            print(f"== {c['name']}", flush=True)
            if not built(c):
                build(c)
            if "example" in c and not os.path.exists(rom(c)):
                build_rom(c)
            check(c)
        print(f"ok: {', '.join(c['name'] for c in chosen)}")
    elif a.cmd == "build":
        build(core(a.core))
    elif a.cmd == "rom":
        build_rom(core(a.core))
    elif a.cmd == "check":
        check(core(a.core))
    elif a.cmd == "deps":
        if not a.bundled and not a.core:
            sys.exit("deps: name a core, or pass --bundled")
        for c in bundled() if a.bundled else [core(a.core)]:
            deps(c)
    elif a.cmd == "bundle":
        for c in bundled():
            if a.build and not built(c):
                # The build's own output goes to stderr: stdout is the list.
                code = subprocess.run([bash(), script(c)], cwd=ROOT, stdout=sys.stderr).returncode
                if code != 0:
                    sys.exit(code)
            if built(c):
                print(c["name"], c["library"], build_id(c), flush=True)
            else:
                print(f"{c['name']}: not built, so not bundled (connectors/{c['name']}/build.sh)", file=sys.stderr)
    elif a.cmd == "sources":
        for c in bundled():
            run([bash(), script(c), "--source", posix(os.path.abspath(a.dir))])
    elif a.cmd == "matrix":
        print("matrix=" + json.dumps(matrix(a.event, a.base), separators=(",", ":")))


if __name__ == "__main__":
    main()
