"""Compare a local DOM microbenchmark on one isolated Linux VM."""

import csv
import os
import re
import select
import shutil
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
SERVO = ROOT / "target" / "release" / "servo-rust-browser"
OUTPUT = ROOT / "benchmark-results-linux.csv"
RESULT = re.compile(r"BENCH_RESULT:([0-9]+(?:\.[0-9]+)?)")
ERROR = re.compile(r"BENCH_ERROR:([^<\r\n]+)")


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, _format, *_args):
        pass


def version(binary):
    try:
        return subprocess.run(
            [binary, "--version"], capture_output=True, text=True, timeout=10, check=False
        ).stdout.strip().splitlines()[0]
    except (OSError, IndexError, subprocess.TimeoutExpired):
        return "unknown"


def chromium_run(binary, url):
    with tempfile.TemporaryDirectory(prefix="browser-bench-") as profile:
        try:
            completed = subprocess.run(
                [
                    binary, "--headless=new", "--dump-dom", "--disable-gpu",
                    "--disable-background-networking", "--disable-component-update",
                    "--disable-sync", "--disable-extensions", "--no-first-run",
                    "--no-default-browser-check", f"--user-data-dir={profile}", url,
                ],
                capture_output=True, text=True, timeout=45, check=False,
            )
        except subprocess.TimeoutExpired:
            return None, "timeout", "browser did not finish in 45 seconds"
        found = RESULT.search(completed.stdout)
        if found:
            return float(found.group(1)), "ok", ""
        error = ERROR.search(completed.stdout)
        return None, "error", (error.group(1) if error else completed.stderr[-400:])


def firefox_run(binary, url):
    from selenium import webdriver
    from selenium.webdriver.firefox.options import Options
    from selenium.webdriver.firefox.service import Service

    options = Options()
    options.binary_location = binary
    options.add_argument("-headless")
    options.set_preference("toolkit.telemetry.enabled", False)
    options.set_preference("datareporting.healthreport.uploadEnabled", False)
    options.set_preference("app.update.enabled", False)
    options.set_preference("browser.safebrowsing.malware.enabled", False)
    options.set_preference("browser.safebrowsing.phishing.enabled", False)
    options.set_preference("network.prefetch-next", False)
    geckodriver = shutil.which("geckodriver")
    if not geckodriver:
        return None, "unavailable", "geckodriver not found"
    driver = None
    try:
        driver = webdriver.Firefox(options=options, service=Service(geckodriver))
        driver.set_page_load_timeout(45)
        driver.get(url)
        limit = time.monotonic() + 45
        while time.monotonic() < limit:
            title = driver.title
            found = RESULT.search(title)
            if found:
                return float(found.group(1)), "ok", ""
            error = ERROR.search(title)
            if error:
                return None, "error", error.group(1)
            time.sleep(0.1)
        return None, "timeout", "page title did not report a result"
    except Exception as exc:
        return None, "error", str(exc)[-400:]
    finally:
        if driver:
            driver.quit()


def servo_run(url):
    with tempfile.TemporaryDirectory(prefix="servo-bench-") as profile:
        env = os.environ.copy()
        env["SERVO_BROWSER_DATA_DIR"] = profile
        env["RUST_LOG"] = "error"
        env["LIBGL_ALWAYS_SOFTWARE"] = "1"
        env["GALLIUM_DRIVER"] = "llvmpipe"
        with tempfile.TemporaryFile(mode="w+t", encoding="utf-8") as errors:
            process = subprocess.Popen(
                [str(SERVO), url], stdout=subprocess.PIPE, stderr=errors,
                text=True, bufsize=1, env=env,
            )
            try:
                limit = time.monotonic() + 45
                while time.monotonic() < limit:
                    ready, _, _ = select.select([process.stdout], [], [], max(0, limit - time.monotonic()))
                    if not ready:
                        break
                    line = process.stdout.readline()
                    if not line:
                        break
                    found = RESULT.search(line)
                    if found:
                        try:
                            from mss import mss

                            time.sleep(1)
                            with mss() as screen:
                                screen.shot(output=str(ROOT / "servo-browser-linux-vm.png"))
                        except Exception as exc:
                            print(f"Servo screenshot unavailable: {exc}", flush=True)
                        return float(found.group(1)), "ok", ""
                    error = ERROR.search(line)
                    if error:
                        return None, "error", error.group(1)
                errors.seek(0)
                return None, "error" if process.poll() is not None else "timeout", errors.read()[-600:]
            finally:
                if process.poll() is None:
                    process.kill()
                process.wait(timeout=10)
                process.stdout.close()


def main():
    if not SERVO.is_file():
        raise SystemExit(f"Servo executable missing: {SERVO}")
    server = ThreadingHTTPServer(
        ("127.0.0.1", 0), partial(QuietHandler, directory=str(ROOT))
    )
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    url = f"http://127.0.0.1:{server.server_port}/benchmark/dom.html"
    browsers = [
        ("Chrome", shutil.which("google-chrome"), chromium_run),
        ("Edge", shutil.which("microsoft-edge"), chromium_run),
        ("Firefox", shutil.which("firefox"), firefox_run),
        ("Servo Rust Browser", str(SERVO), lambda _binary, address: servo_run(address)),
    ]
    results = []
    try:
        for name, binary, run in browsers:
            if not binary:
                continue
            browser_version = "0.1.1" if name == "Servo Rust Browser" else version(binary)
            for number in range(1, 4):
                ms, status, detail = run(binary, url)
                results.append({
                    "Browser": name, "Version": browser_version, "Run": number,
                    "Milliseconds": "" if ms is None else ms,
                    "Status": status, "Detail": detail.replace("\n", " "),
                })
                print(f"{name} run {number}: {status} {ms} ms {detail[:120]}", flush=True)
    finally:
        server.shutdown()
        server.server_close()
    with OUTPUT.open("w", newline="", encoding="utf-8") as file:
        writer = csv.DictWriter(file, fieldnames=results[0].keys())
        writer.writeheader()
        writer.writerows(results)
    for name in dict.fromkeys(row["Browser"] for row in results):
        values = [float(row["Milliseconds"]) for row in results if row["Browser"] == name and row["Status"] == "ok"]
        if values:
            print(f"Median {name}: {statistics.median(values):.3f} ms ({len(values)} runs)", flush=True)
    if not any(row["Browser"] == "Servo Rust Browser" and row["Status"] == "ok" for row in results):
        raise SystemExit("Servo produced no valid benchmark result on the Linux VM")


if __name__ == "__main__":
    main()
