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
    binary = str(Path(sys.argv[1] if len(sys.argv) > 1 else "target/debug/blab").resolve())
    with tempfile.TemporaryDirectory(prefix="blab-tui-test-") as temporary:
        root = Path(temporary)
        config = root / "config/blab"
        config.mkdir(parents=True)
        (config / "keys.env").write_text("GROQ_API_KEY=not-a-real-key\n")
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
            wait_for("Step1of4")
            print("PASS: setup opens guided onboarding")
            # Leave the welcome without approving startup or touching the real service.
            os.write(master, b"\x1b[D")
            wait_for("Controlcenter")
            os.write(master, b"\x1b[C")
            wait_for("aadd\u00b7iimport")
            os.write(master, b"\x1b[D")
            read_for(0.15)
            os.write(master, b"\x1b[B\x1b[C")
            wait_for("Holdshortcut")
            os.write(master, b"\x1b[C")
            wait_for("Holdshortcut(forexampleMeta+Space)")
            os.write(master, b"\x1b[H\x15Ctrl+Alt+Space\r")
            read_for(0.2)
            assert 'shortcut = "Ctrl+Alt+Space"' in (config / "config.toml").read_text()
            assert "setup_complete = false" in (config / "config.toml").read_text()
            os.write(master, b"\x1b[D\x1b[A\x1b[C")
            read_for(0.2)
            print("PASS: arrow navigation and editing preserve onboarding state")
            os.write(master, b"a")
            wait_for("AddGroqAPIkey(hidden)")
            fake_secret = b"DO_NOT_ECHO_THIS_TEST_INPUT"
            os.write(master, fake_secret)
            read_for(0.2)
            assert fake_secret.decode() not in screen(), "Secret input was echoed"
            print("PASS: secret entry stays hidden")
            os.write(master, b"\x1b")
            read_for(0.15)
            os.write(master, b"\x03")
            read_for(0.2)
            assert process.wait(timeout=3) == 0, "Ctrl+C did not exit cleanly"
            read_for(0.05)
            assert b"\x1b[?1049l" in output, "Alternate terminal screen was not restored"
            print("PASS: Ctrl+C exits and restores the terminal")
            config_file = config / "config.toml"
            config_file.write_text(config_file.read_text().replace("setup_complete = false", "setup_complete = true"))
            output.clear()
            master2, slave2 = pty.openpty()
            fcntl.ioctl(slave2, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 110, 0, 0))
            os.close(master)
            master = master2
            process = subprocess.Popen([binary], stdin=slave2, stdout=slave2, stderr=slave2, env=environment)
            os.close(slave2)
            wait_for("Controlcenter")
            assert "Step1of4" not in re.sub(r"\s+", "", screen())
            os.write(master, b"q")
            assert process.wait(timeout=3) == 0
            print("PASS: normal invocation opens the control center")
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=3)
            os.close(master)


if __name__ == "__main__":
    main()
