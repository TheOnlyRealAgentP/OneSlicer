"""The core for Linux instead of the app on the test device, for engine.py: LINUX=1 engine.py. It runs in the closed Debian
system (linux/root.sh: no network, sees only the project folder) with a limit for memory. Only for plugins that do no harm:
engine.py leaves out the bad ones here, they belong on the test device. Needs a Linux build (linux/engine.sh,
`linux/rust.sh build -p core-api --example serve`). LIN: the project folder of that build."""
import json
import os
import queue
import shutil
import signal
import subprocess
import threading
import time

ROOT = os.path.abspath(os.environ.get("LIN", os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../..")))
HOME = os.path.abspath(os.environ.get("LIN_DATA", os.path.join(ROOT, "tmp/plugin-tests")))
DATA = HOME + "/OrcaSlicer"
PACKAGE = "linux"


class EngineError(Exception):
    pass


class Core:
    now = None
    last_end = {"why": "", "ms": 0}

    def __init__(self):
        os.makedirs(DATA, exist_ok=True)
        env = {**os.environ, "SLICERS": ROOT, "KEEP": "LAST_END", "LAST_END": json.dumps(Core.last_end)}
        args = ["/w/build/rust-linux/release/examples/serve", "/w/build/engine-linux/mobile-core/liborcacore.so", "/w/build/resources-linux", DATA.replace(ROOT, "/w")]
        self.p = subprocess.Popen(["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0", ROOT + "/app/linux/root.sh", "run", *args],
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=open(HOME + "/core.log", "ab"), text=True, env=env)
        self.waiting, self.lock, self.n = {"ready": queue.Queue()}, threading.Lock(), 0
        threading.Thread(target=self.read, daemon=True).start()

    def read(self):
        for line in self.p.stdout:
            try:
                r = json.loads(line.replace("/w/", ROOT + "/"))
            except ValueError:
                continue   # something the core printed
            q = self.waiting.get(r.get("id"))
            if q:
                q.put(r)
        code = self.p.wait()
        Core.last_end = {"why": "crash" if code in (-signal.SIGSEGV, -signal.SIGABRT, -signal.SIGBUS, -signal.SIGILL) else Core.last_end.get("next", ""), "ms": int(time.time() * 1000)}
        for q in list(self.waiting.values()):
            q.put(None)

    def ask(self, timeout, **q):
        with self.lock:
            self.n += 1
            i = self.n
            self.waiting[i] = queue.Queue()
            try:
                self.p.stdin.write(json.dumps({"id": i, **q}).replace(ROOT + "/", "/w/") + "\n")
                self.p.stdin.flush()
            except OSError:
                raise ConnectionError("the core is gone")
        try:
            r = self.waiting[i].get(timeout=timeout)
        except queue.Empty:
            raise TimeoutError(f"no answer to {q.get('cmd') or q['op']} in {timeout} s")
        finally:
            del self.waiting[i]
        if r is None:
            raise ConnectionError("the core is gone")
        if "error" in r:
            raise EngineError(r["error"])
        return r["ok"]


class App:
    last = 0

    def connect(self):
        return self

    def close(self):
        pass

    def ask(self, op, timeout=60, **q):
        return Core.now.ask(timeout, op=op, **q)

    def call(self, cmd, timeout=60, **args):
        return self.ask("call", timeout, cmd=cmd, args=args)

    direct = call

    def pure(self, cmd, timeout=60, **args):
        return self.ask("pure", timeout, cmd=cmd, args=args)

    def events(self, kind=None):
        r = self.ask("events", since=self.last)
        self.last = r["last"]
        return [e for e in r["events"] if kind is None or e["kind"] == kind]

    def asks(self):
        return self.ask("asks")

    def answer(self, **reply):
        return self.ask("answer", args=reply)


def pid():
    return str(Core.now.p.pid) if Core.now and Core.now.p.poll() is None else ""


def stop(why=""):
    if pid():
        Core.last_end = {"next": why}
        Core.now.p.kill()
        Core.now.p.wait()
        time.sleep(0.3)


def shell(command, check=True, timeout=120):
    """The few things engine.py asks of the device."""
    if command.startswith("am force-stop"):
        stop("user")
    elif "disable" in command:
        os.environ["PIP_INDEX_URL"] = "http://127.0.0.1:9/simple"   # nobody answers there
    elif "enable" in command:
        os.environ.pop("PIP_INDEX_URL", None)
    return ""


def in_app(command, check=True, data=None):
    r = subprocess.run(["sh", "-c", command], cwd=DATA, input=data, capture_output=True, timeout=120)
    if check and r.returncode:
        raise RuntimeError(f"{command}: {(r.stderr or r.stdout).decode(errors='replace').strip()}")
    return r.stdout.decode(errors="replace")


def push(path, content):
    if isinstance(content, str):
        content = content.encode()
    full = path if path.startswith("/") else f"{DATA}/{path}"
    os.makedirs(os.path.dirname(full), exist_ok=True)
    open(full, "wb").write(content)
    return full


def start(clear=False, wait=180):
    stop(Core.last_end.get("next", ""))
    if clear:
        shutil.rmtree(DATA, ignore_errors=True)
    Core.now = Core()
    if Core.now.waiting["ready"].get(timeout=wait) is None:
        raise RuntimeError("the core did not start, see " + HOME + "/core.log")
    return App()


def connect(wait=180):
    return App() if pid() else start()
