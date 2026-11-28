#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Real PTY regression check; no microphone, network calls, or real credentials."""
import fcntl
import os
from pathlib import Path
import pty
import re
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time


def main():
    binary = str(Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/balb").resolve())
    with tempfile.TemporaryDirectory(prefix="balb-tui-test-") as temporary:
        root = Path(temporary)
        config = root / "config/balb"
        config.mkdir(parents=True)
        (config / "keys.env").write_text("GROQ_API_KEY=gsk_FAKE_CONFIG_KEY_NEVER_SENT_TO_NETWORK\n")
        (config / "config.toml").write_text(f'key_file = "{config / "keys.env"}"\n')
        master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 15, 60, 0, 0))
        environment = {key: value for key, value in os.environ.items() if not key.startswith("GROQ_API_KEY")}
        environment.update(TERM="xterm-256color", XDG_CONFIG_HOME=str(root / "config"), XDG_STATE_HOME=str(root / "state"))
        process = subprocess.Popen([binary, "setup"], stdin=slave, stdout=slave, stderr=slave, env=environment)
        os.close(slave)
        output = bytearray()

        def read_for(seconds):
            deadline = time.monotonic() + seconds
            while time.monotonic() < deadline:
                if select.select([master], [], [], 0.03)[0]:
                    try:
                        data = os.read(master, 65536)
                        if not data:
                            return
                        output.extend(data)
                    except OSError:
                        return

        def screen():
            ansi = r"\x1b(?:\[[0-?]*[ -/]*[@-~]|[ -/]*[@-~])"
            return re.sub(ansi, "", output.decode(errors="replace"))

        def wait_for(text):
            deadline = time.monotonic() + 6
            while text not in re.sub(r"\s+", "", screen()):
                assert time.monotonic() < deadline, f"TUI did not display {text!r}"
                assert process.poll() is None, "TUI exited unexpectedly"
                read_for(0.05)

        try:
            wait_for("Resizeterminal")
            print("PASS: small terminal gets resize guidance")
            fcntl.ioctl(master, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 110, 0, 0))
            os.kill(process.pid, signal.SIGWINCH)
            wait_for("ChooseyourHOLDshortcut")
            print("PASS: first run asks for the hold shortcut")
            os.write(master, b"\r")
            read_for(0.2)
            assert "setup_complete = true" in (config / "config.toml").read_text()
            os.write(master, b"\r")
            wait_for("APIkeys\u00b7aadd")
            os.write(master, b"a")
            wait_for("AddGroqAPIkey(hidden)")
            fake_secret = b"gsk_HIDDEN_INPUT_REGRESSION_123456789"
            os.write(master, fake_secret)
            read_for(0.2)
            assert fake_secret.decode() not in screen(), "Secret input was echoed"
            print("PASS: secret entry stays hidden")
            os.write(master, b"\x03")
            read_for(0.2)
            assert process.wait(timeout=3) == 0, "Ctrl+C did not exit cleanly"
            read_for(0.05)
            assert b"\x1b[?1049l" in output, "Alternate terminal screen was not restored"
            print("PASS: Ctrl+C exits and restores the terminal")
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=3)
            os.close(master)


if __name__ == "__main__":
    main()
