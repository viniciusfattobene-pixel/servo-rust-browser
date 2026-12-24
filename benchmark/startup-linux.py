"""Measure and capture the browser's real start page on a Linux VM."""

import csv
import os
import subprocess
import tempfile
import time
from pathlib import Path

from mss import mss

ROOT = Path(__file__).resolve().parents[1]
BROWSER = ROOT / "target" / "release" / "servo-rust-browser"
OUTPUT = ROOT / "startup-results-linux.csv"
IMAGE = ROOT / "servo-home-linux-vm.png"
PAGE_TITLE = "Início — Servo Rust Browser"


def window_title(pid):
    windows = subprocess.run(
        ["xdotool", "search", "--pid", str(pid)],
        capture_output=True, text=True, check=False,
    ).stdout.splitlines()
    for window in windows:
        title = subprocess.run(
            ["xdotool", "getwindowname", window],
            capture_output=True, text=True, check=False,
        ).stdout.strip()
        if PAGE_TITLE in title:
            return title
    return None


def rss_kib(pid):
    try:
        for line in Path(f"/proc/{pid}/status").read_text().splitlines():
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except OSError:
        pass
    return None


def measure(number):
    with tempfile.TemporaryDirectory(prefix="servo-home-") as profile:
        env = os.environ.copy()
        env.update({
            "SERVO_BROWSER_DATA_DIR": profile,
            "RUST_LOG": "error",
            "LIBGL_ALWAYS_SOFTWARE": "1",
            "GALLIUM_DRIVER": "llvmpipe",
        })
        start = time.monotonic()
        with tempfile.TemporaryFile(mode="w+t", encoding="utf-8") as errors:
            process = subprocess.Popen(
                [str(BROWSER)], stdout=subprocess.DEVNULL, stderr=errors, env=env,
            )
            try:
                deadline = start + 45
                while time.monotonic() < deadline:
                    if process.poll() is not None:
                        errors.seek(0)
                        raise RuntimeError(f"browser exited early: {errors.read()[-600:]}")
                    if window_title(process.pid):
                        elapsed_ms = round((time.monotonic() - start) * 1000, 1)
                        time.sleep(1.2)
                        memory = rss_kib(process.pid)
                        if number == 1:
                            with mss() as screen:
                                frame = screen.grab(screen.monitors[1])
                                pixels = frame.rgb
                                sampled_colors = {
                                    pixels[i:i + 3] for i in range(0, len(pixels) - 2, 300)
                                }
                                screen.shot(output=str(IMAGE))
                            print(f"start page image: {IMAGE.stat().st_size} bytes, "
                                  f"{len(sampled_colors)} sampled colors", flush=True)
                            if len(sampled_colors) < 8:
                                raise RuntimeError("start page image appears blank")
                        return {"Run": number, "TitleReadyMs": elapsed_ms, "ProcessRssKiB": memory}
                    time.sleep(0.1)
                errors.seek(0)
                raise RuntimeError(f"start page title was not ready in 45 seconds: {errors.read()[-600:]}")
            finally:
                if process.poll() is None:
                    process.kill()
                process.wait(timeout=10)


def main():
    if not BROWSER.is_file():
        raise SystemExit(f"browser missing: {BROWSER}")
    results = [measure(number) for number in range(1, 4)]
    with OUTPUT.open("w", newline="", encoding="utf-8") as file:
        writer = csv.DictWriter(file, fieldnames=results[0].keys())
        writer.writeheader()
        writer.writerows(results)
    for result in results:
        print(result, flush=True)
    if not IMAGE.is_file() or IMAGE.stat().st_size < 1024:
        raise SystemExit("start page screenshot missing or empty")


if __name__ == "__main__":
    main()
