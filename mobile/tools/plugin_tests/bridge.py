"""Talks to the engine of a debug build on the test device (TestBridge.kt), for the test scripts next to this file."""
import json
import os
import socket
import subprocess
import time

ADB = [os.path.expanduser("~/Android/Sdk/platform-tools/adb"), "-s", os.environ.get("DEVICE", "emulator-5590")]
PACKAGE = os.environ.get("PACKAGE", "io.github.theonlyrealagentp.slicer.dev")
PORT = int(os.environ.get("BRIDGE_PORT", "47915"))
DATA = f"/data/data/{PACKAGE}/files/OrcaSlicer"


class EngineError(Exception):
    pass


def adb(*a, check=True, data=None, timeout=120):
    r = subprocess.run([*ADB, *a], input=data, capture_output=True, timeout=timeout)
    if check and r.returncode:
        raise RuntimeError(f"adb {' '.join(a)}: {r.stderr.decode(errors='replace').strip()}")
    return r.stdout.decode(errors="replace")


def shell(command, check=True, timeout=120):
    return adb("shell", command, check=check, timeout=timeout)


def in_app(command, check=True, data=None):
    """Runs a shell command as the app, in its data folder."""
    q = command.replace("'", "'\\''")
    r = subprocess.run([*ADB, "shell", f"run-as {PACKAGE} sh -c '{q}'"], input=data, capture_output=True, timeout=120)
    if check and r.returncode:
        raise RuntimeError(f"{command}: {(r.stderr or r.stdout).decode(errors='replace').strip()}")
    return r.stdout.decode(errors="replace")


def push(path, content):
    """Writes a file into the app's data folder (path relative to it, or absolute inside the app)."""
    if isinstance(content, str):
        content = content.encode()
    full = path if path.startswith("/") else f"{DATA}/{path}"
    in_app(f'mkdir -p "{os.path.dirname(full)}"; cat > "{full}"', data=content)
    return full


def pid():
    return shell(f"pidof {PACKAGE}", check=False).strip()


class App:
    def __init__(self):
        self.sock = None
        self.last = 0

    def connect(self):
        self.close()
        adb("forward", f"tcp:{PORT}", "localabstract:slicer-test")
        self.sock = socket.create_connection(("127.0.0.1", PORT), timeout=5)
        self.file = self.sock.makefile("rw", encoding="utf-8")
        self.sock.settimeout(None)
        return self

    def close(self):
        if self.sock:
            self.file.close()
            self.sock.close()
            self.sock = None

    def ask(self, op, timeout=60, **q):
        self.sock.settimeout(timeout)
        self.file.write(json.dumps({"id": 1, "op": op, **q}) + "\n")
        self.file.flush()
        line = self.file.readline()
        if not line:
            raise ConnectionError("the app is gone")
        r = json.loads(line)
        if "error" in r:
            raise EngineError(r["error"])
        return r["ok"]

    def call(self, cmd, timeout=60, **args):
        return self.ask("call", timeout, cmd=cmd, args=args)

    def direct(self, cmd, timeout=60, **args):
        return self.ask("direct", timeout, cmd=cmd, args=args)

    def pure(self, cmd, timeout=60, **args):
        return self.ask("pure", timeout, cmd=cmd, args=args)

    def events(self, kind=None):
        r = self.ask("events", since=self.last)
        self.last = r["last"]
        out = []
        for e in r["events"]:
            try:
                e["data"] = json.loads(e["data"])
            except ValueError:
                pass
            if kind is None or e["kind"] == kind:
                out.append(e)
        return out

    def asks(self):
        return self.ask("asks")

    def answer(self, **reply):
        return self.ask("answer", args=reply)

    def wait_ask(self, timeout=20):
        end = time.time() + timeout
        while time.time() < end:
            a = self.asks()
            if a:
                return a[0]
            time.sleep(0.1)
        raise TimeoutError("no question came")


def start(clear=False, wait=180):
    """Starts the app fresh and waits until the engine is ready."""
    shell(f"am force-stop {PACKAGE}")
    if clear:
        shell(f"pm clear {PACKAGE}")
    shell(f"am start -W -n {PACKAGE}/org.orcaport.mobile.MainActivity")
    return connect(wait)


def connect(wait=180):
    end = time.time() + wait
    app = App()
    while time.time() < end:
        try:
            app.connect()
            r = app.ask("ready", timeout=10)
            if r["error"]:
                raise RuntimeError(r["error"])
            if r["ready"]:
                return app
        except (OSError, ValueError):
            pass
        time.sleep(0.5)
    raise TimeoutError("the app did not get ready")


def log(lines=200, grep=None):
    t = shell(f"logcat -d -t {lines}", check=False)
    return "\n".join(x for x in t.splitlines() if grep is None or grep in x)
