"""Runs the Python text that PluginMaker.cpp gives the interpreter at the start, with a pretend slicer. usage: python3.14 boot_test.py"""
import ctypes, os, re, sys, threading, time, types

here = os.path.dirname(os.path.abspath(__file__))
boot = re.search(r'BOOT\[\] = R"PY\((.*?)\)PY"', open(os.path.join(here, "../../core/src/PluginMaker.cpp"), encoding="utf-8").read(), re.S).group(1)
said, key = [], threading.local()
s = types.ModuleType("_slicer")
s.cache, s.temp = "/tmp/pk-cache", "/tmp"
s.write = lambda error, b: said.append((getattr(key, "v", ""), error, b))
s.current = lambda: getattr(key, "v", "")
s.adopt = lambda k: setattr(key, "v", k)
names = {"__name__": "slicer_boot"}
s.stop = lambda ident: ctypes.pythonapi.PyThreadState_SetAsyncExc(ctypes.c_ulong(ident), ctypes.py_object(names["PluginStopped"]))
sys.modules["_slicer"] = s
out = sys.stdout
exec(boot, names)
key.v = "me"
print("hi \U0001F600", "x" * 50000)
print("\udc80 odd", file=sys.stderr)
assert said[0][:2] == ("me", False) and "\U0001F600".encode() in said[0][2] and len(said[0][2]) < 21000 and any(x[1] for x in said)
for code in ("os._exit(1)", "os.abort()"):
    try:
        exec(code)
        raise SystemExit("closed")
    except RuntimeError as e:
        assert "whole app" in str(e)
t = time.monotonic(); time.sleep(0.5); assert 0.49 < time.monotonic() - t < 0.7
t = time.monotonic(); assert threading.Event().wait(0.5) is False; assert 0.49 < time.monotonic() - t < 0.7
e = threading.Event(); threading.Timer(0.4, e.set).start(); t = time.monotonic(); assert e.wait() and time.monotonic() - t < 0.6
ended = []


def work(f):
    try:
        f()
    except BaseException as x:
        ended.append(type(x).__name__ + " " + s.current())


th = [threading.Thread(target=work, args=(f,)) for f in (lambda: time.sleep(99), lambda: threading.Event().wait(), lambda: threading.current_thread() and [x for x in iter(int, 1)])]
for x in th:
    x.start()
time.sleep(0.3)
assert names["end_threads"]("somebody") == 0 and names["end_threads"]("me") >= 3
for x in th:
    x.join(3)
    assert not x.is_alive()
assert ended == ["PluginStopped me"] * 3, ended
c = names["check"]
assert c("x = 1\n") is None and c("x = (\n")[0] == 1 and c("a\0b") and c("def f(:\n")[2] and c("(" * 5000)
print("all good", file=out)
