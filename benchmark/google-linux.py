"""Capture a public Google search page in the Servo browser on the Linux VM.

Diagnostic only: Google may serve a challenge or fail on a VM network.
"""
import os
import subprocess
import tempfile
import time
from pathlib import Path

from mss import mss

ROOT = Path(__file__).resolve().parents[1]
BROWSER = ROOT / "target" / "release" / "servo-rust-browser"
OUTPUT = ROOT / "servo-google-linux-vm.png"
REPORT = ROOT / "google-load-linux.txt"
URL = "https://www.google.com/search?q=servo+browser"


def titles_for(pid):
    result = subprocess.run(
        ["xdotool", "search", "--pid", str(pid)],
        capture_output=True, text=True, check=False,
    )
    titles = []
    for window in result.stdout.splitlines():
        title = subprocess.run(
            ["xdotool", "getwindowname", window],
            capture_output=True, text=True, check=False,
        ).stdout.strip()
        if title:
            titles.append(title)
    return titles


def main():
    with tempfile.TemporaryDirectory(prefix="servo-google-") as profile:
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
                [str(BROWSER), URL], stdout=subprocess.DEVNULL, stderr=errors, env=env,
            )
            try:
                titles = []
                while time.monotonic() - start < 40:
                    if process.poll() is not None:
                        errors.seek(0)
                        raise RuntimeError(f"browser exited early: {errors.read()[-600:]}")
                    titles = titles_for(process.pid)
                    if titles:
                        break
                    time.sleep(0.25)
                if not titles:
                    raise RuntimeError("browser window did not appear in 40 seconds")
                time.sleep(8)
                titles = titles_for(process.pid)
                with mss() as screen:
                    screen.shot(output=str(OUTPUT))
                if OUTPUT.stat().st_size < 1024:
                    raise RuntimeError("Google screenshot was empty")
                elapsed = round(time.monotonic() - start, 1)
                REPORT.write_text(
                    f"ElapsedSeconds: {elapsed}\n"
                    f"WindowTitle: {titles[0] if titles else 'unavailable'}\n"
                    "This is a diagnostic screenshot, not a page-load benchmark.\n",
                    encoding="utf-8",
                )
                print(REPORT.read_text(encoding="utf-8"), flush=True)
            finally:
                if process.poll() is None:
                    process.kill()
                process.wait(timeout=10)


if __name__ == "__main__":
    main()
