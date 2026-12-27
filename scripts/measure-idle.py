"""Measure the local Dev UI process in two disposable homes on macOS."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

root = Path(__file__).resolve().parents[1]
binary = root / 'target/debug/togok'


def read(helper, pid):
    return tuple(map(int, subprocess.check_output([helper, str(pid)]).split()))


def measure(helper, home, enabled):
    data = home / '.togok-dev'
    data.mkdir(parents=True)
    (home / 'Development').mkdir()
    (data / 'settings.json').write_text(json.dumps({
        'welcome_done': True, 'first_scan_pending': False, 'check_updates': False,
        'menu_bar': enabled, 'low_space_gb': 10 if enabled else 0,
    }))
    child = subprocess.Popen([binary, '--ui'], env={**os.environ, 'HOME': str(home)})
    try:
        scans = data / 'measurements.json'
        for _ in range(300):
            if child.poll() is not None:
                raise RuntimeError('Dev UI exited before sampling')
            if scans.exists():
                break
            time.sleep(0.1)
        else:
            raise RuntimeError('Initial scan did not finish')
        time.sleep(5)
        initial = scans.read_bytes()
        start = time.monotonic()
        cpu, footprint, energy = read(helper, child.pid)
        time.sleep(65)
        end_cpu, end_footprint, end_energy = read(helper, child.pid)
        elapsed = time.monotonic() - start
        print(json.dumps(dict(enabled=enabled, seconds=round(elapsed, 2),
            cpu_percent=round((end_cpu - cpu) / 1e7 / elapsed, 3),
            start_mib=round(footprint / 2**20, 2), end_mib=round(end_footprint / 2**20, 2),
            energy_mj=round((end_energy - energy) / 1e6, 3),
            unchanged_scans=initial == scans.read_bytes())), flush=True)
    finally:
        child.terminate()
        child.wait(timeout=10)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as directory:
        base = Path(directory)
        helper = base / 'sample'
        subprocess.run(['clang', root / 'scripts/idle-sample.c', '-o', helper], check=True)
        for enabled in [False, True]:
            measure(helper, base / str(enabled), enabled)
