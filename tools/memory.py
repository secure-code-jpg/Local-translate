"""Sample the release memory stress test on Linux. Run from the repository root."""

import argparse
from collections import Counter
import json
import os
from pathlib import Path
import select
import subprocess

from baseline import snapshot


def run(binary):
    test = "translation::benchmark::baseline::memory_stress"
    command = [binary, "--ignored", "--exact", "--nocapture", "--test-threads=2", test]
    children = set()
    counts = Counter()
    checkpoints = Counter()
    peak_rss = peak_pss = 0
    cached_ticks = restart_ns = None
    phase = None
    denied = 0
    pending = b""
    with subprocess.Popen(command, stdout=subprocess.PIPE) as process:
        root = Path(f"/proc/{process.pid}")
        while True:
            try:
                _, stats = snapshot(process.pid)
                denied = 0
            except PermissionError:
                # Linux can temporarily deny access during exec or teardown.
                denied += 1
                if denied > 5:
                    raise
                stats = None
            except (FileNotFoundError, ProcessLookupError):
                # The child may exit while its procfs files are being read.
                stats = None
            if stats:
                if stats["processes"] > 2:
                    raise RuntimeError("Unexpected concurrent helpers")
                if stats["child_pid"]:
                    children.add(stats["child_pid"])
                peak_rss = max(peak_rss, stats["rss"])
                peak_pss = max(peak_pss, stats["pss"])
                if phase:
                    checkpoints[phase] += 1
                    report = dict(
                        phase=phase, rss=stats["rss"], pss=stats["pss"],
                        peak_rss=peak_rss, peak_pss=peak_pss,
                        helpers=stats["processes"] - 1, seen=len(children),
                        rust_fds=len(list((root / "fd").iterdir())),
                    )
                    if phase == "cached":
                        if report["helpers"]:
                            raise RuntimeError("Cache hit unexpectedly started a helper")
                        cached_ticks = stats["ticks"]
                    elif phase == "restarted":
                        if cached_ticks is None or not restart_ns or report["helpers"] != 1:
                            raise RuntimeError("Missing post-idle restart")
                        report["request_ms"] = restart_ns / 1e6
                        report["cpu_ms"] = (stats["ticks"] - cached_ticks) * 1000 / os.sysconf("SC_CLK_TCK")
                    print(json.dumps(report), flush=True)
                    peak_rss = peak_pss = 0
                    phase = None
            if not select.select([process.stdout], [], [], 0.05)[0]:
                continue
            block = os.read(process.stdout.fileno(), 4096)
            if not block:
                break
            pending += block
            if len(pending) > 8192:
                raise RuntimeError("Unexpected test output")
            while b"\n" in pending:
                line, pending = pending.split(b"\n", 1)
                fields = line.decode().split()
                if fields[:1] == ["memory"]:
                    phase = fields[1]
                if fields[:1] == ["sample"]:
                    counts[fields[1]] += 1
                    if fields[1] == "restart":
                        restart_ns = int(fields[2])
        expected = Counter(sentence=100, change=50, maximum=3, cancel=50,
                           recover=1, repeat=1, restart=1)
        expected_checkpoints = Counter(empty=1, sentences=5, switches=5, tabs=5,
                                       maximum=3, canceled=5, recovered=1, idle=1,
                                       cached=1, restarted=1, shutdown=1)
        if process.wait() or counts != expected or checkpoints != expected_checkpoints:
            raise RuntimeError("Incomplete memory stress test")
    if any(Path(f"/proc/{pid}").exists() for pid in children):
        raise RuntimeError("A helper survived test shutdown")
    print(json.dumps(dict(completed=counts, helpers_seen=len(children))))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    run(parser.parse_args().binary)
