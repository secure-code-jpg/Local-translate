"""Run the release test binary from the repository root on Linux."""

import argparse
import json
import os
from pathlib import Path
import select
import subprocess
import time


def prepare_cache(binary, case, cold):
    root = Path("assets/firefox")
    directories = [root / "nl-en", root / "en-de", root / "bergamot"]
    files = [root / "node", root / "translate.mjs"]
    if case == "dictionary":
        directories = [Path("assets/wordnet-2025")]
        files = []
    elif case == "layout":
        directories = []
        files = [binary]
    for directory in directories:
        files.extend(path for path in directory.rglob("*") if path.is_file())
    for path in files:
        with path.open("rb") as source:
            if cold:
                os.posix_fadvise(source.fileno(), 0, 0, os.POSIX_FADV_DONTNEED)
            else:
                while source.read(1024 * 1024):
                    pass


def snapshot(pid):
    # The Rust worker thread owns the Node child. Its Wasm worker is a thread.
    root = Path(f"/proc/{pid}")
    processes = [root]
    for stat in Path("/proc").glob("[0-9]*/stat"):
        try:
            parent = stat.read_bytes().rsplit(b")", 1)[1].split()[1]
        except (FileNotFoundError, ProcessLookupError, PermissionError):
            continue
        if int(parent) == pid:
            processes.append(stat.parent)
    totals = dict(ticks=0, rss=0, pss=0, read_bytes=0, rchar=0)
    totals["processes"] = len(processes)
    totals["child_pid"] = int(processes[1].name) if len(processes) == 2 else None
    for process in processes:
        fields = (process / "stat").read_text().rsplit(")", 1)[1].split()
        totals["ticks"] += int(fields[11]) + int(fields[12])
        for file in ("smaps_rollup", "io"):
            for line in (process / file).read_text().splitlines():
                key, _, value = line.partition(":")
                if key.lower() in totals:
                    totals[key.lower()] += int(value.split()[0])
    return time.monotonic(), totals


def sample_resources(pid, phase, result, phase_start):
    try:
        now, stats = snapshot(pid)
    except (ProcessLookupError, FileNotFoundError):
        return phase_start
    if phase in ("idle", "active") and stats["processes"] != 2:
        raise RuntimeError("Missing translation child")
    for key in ("rss", "pss"):
        peak = f"{phase}_peak_{key}_kib"
        result[peak] = max(result.get(peak, 0), stats[key])
    if phase == "loading":
        for key in ("rchar", "read_bytes"):
            result[key] = max(result.get(key, 0), stats[key])
        return None
    if phase_start is None:
        return now, stats["ticks"]
    seconds = now - phase_start[0]
    ticks = stats["ticks"] - phase_start[1]
    result[f"{phase}_cpu"] = 100 * ticks / os.sysconf("SC_CLK_TCK") / seconds
    return phase_start


def measure(binary, case, cold):
    prepare_cache(binary, case, cold)
    env = os.environ.copy()
    env.pop("BASELINE_FIRST_ONLY", None)
    if cold:
        env["BASELINE_FIRST_ONLY"] = "1"
    command = [binary, "--ignored", "--exact", "--nocapture", "--test-threads=2",
               f"translation::benchmark::baseline::{case}"]
    result = {"case": case, "cold": cold}
    phase = "loading" if case in ("direct", "pivot") else None
    phase_start = None
    started = time.monotonic()
    with subprocess.Popen(command, env=env, stdout=subprocess.PIPE) as process:
        pending = b""
        while True:
            if phase:
                phase_start = sample_resources(process.pid, phase, result, phase_start)
            if not select.select([process.stdout], [], [], 0.05)[0]:
                continue
            block = os.read(process.stdout.fileno(), 4096)
            if not block:
                break
            pending += block
            if len(pending) > 8192:
                raise ValueError("Unexpected benchmark output")
            while b"\n" in pending:
                line, pending = pending.split(b"\n", 1)
                fields = line.decode().split()
                if fields[:1] == ["phase"]:
                    phase = fields[1]
                    phase_start = None
                if fields[:1] == ["sample"]:
                    _, name, nanos, words = fields
                    result[f"{name}_ms"] = int(nanos) / 1e6
                    if case in ("layout", "dictionary") and name == "first":
                        phase = "loading"
                    if case == "layout" and name == "first":
                        result["launch_ms"] = (time.monotonic() - started) * 1000
                    if name in ("medium", "long", "max"):
                        result[f"{name}_wps"] = int(words) * 1e9 / int(nanos)
                    if name == "edited":
                        phase = None
        if process.wait() or "first_ms" not in result:
            raise RuntimeError(f"Failed to measure {case}")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--rounds", default=5, type=int, choices=range(1, 31))
    args = parser.parse_args()
    for trial in range(args.rounds):
        for case in ("layout", "dictionary", "direct", "pivot"):
            for cold in (True, False):
                print(json.dumps({"trial": trial, **measure(args.binary, case, cold)}), flush=True)


if __name__ == "__main__":
    main()
