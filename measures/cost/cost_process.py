"""Child-process execution and peak-RSS measurement for the cost driver."""
import json
import os
import subprocess
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def wait_for_child(process, timeout):
    deadline = time.monotonic() + timeout
    while True:
        try:
            pid, status, usage = os.wait4(process.pid, os.WNOHANG)
        except InterruptedError:
            continue
        if pid == process.pid:
            process.returncode = os.waitstatus_to_exitcode(status)
            return status, usage
        if time.monotonic() >= deadline:
            process.kill()
            _, status, usage = os.wait4(process.pid, 0)
            process.returncode = os.waitstatus_to_exitcode(status)
            raise TimeoutError(f"command timed out after {timeout} seconds")
        time.sleep(0.005)


def run_process(args, timeout):
    start = time.monotonic_ns()
    with tempfile.TemporaryFile(
        mode="w+t", encoding="utf-8"
    ) as stdout, tempfile.TemporaryFile(
        mode="w+t", encoding="utf-8"
    ) as stderr:
        process = subprocess.Popen(
            [str(arg) for arg in args],
            cwd=ROOT,
            stdout=stdout,
            stderr=stderr,
            text=True,
        )
        try:
            _, usage = wait_for_child(process, timeout)
        except BaseException:
            if process.returncode is None:
                process.kill()
                try:
                    os.wait4(process.pid, 0)
                except ChildProcessError:
                    pass
                process.returncode = 1
            raise
        stdout.seek(0)
        output = stdout.read()
        stderr.seek(0)
        error = stderr.read()
    wall_us = (time.monotonic_ns() - start) // 1000
    if process.returncode:
        raise RuntimeError(f"command failed ({process.returncode}): {error}")
    # Linux reports ru_maxrss in KiB.
    return output, wall_us, usage.ru_maxrss * 1024


def run_json(args, timeout):
    output, wall_us, rss = run_process(args, timeout)
    lines = [line for line in output.splitlines() if line.strip()]
    if not lines:
        raise RuntimeError("command produced no JSON")
    return [json.loads(line) for line in lines], wall_us, rss
