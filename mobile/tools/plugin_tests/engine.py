#!/usr/bin/env python3
"""Runs all example plugins, all templates, one plugin of every kind and all the bad ones in the app on the test device.
usage: engine.py [part of a test's name ...]     needs a debug build (bridge.py). Prints one line for each test."""
import glob, io, json, os, sys, threading, time, traceback, zipfile

if os.environ.get("LINUX"):
    import linux_app as bridge
else:
    import bridge
DATA, EngineError, in_app, push = bridge.DATA, bridge.EngineError, bridge.in_app, bridge.push

ORCA = os.environ.get("ORCA", os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../work/orca"))
app = None
TESTS = []


def test(f):
    TESTS.append(f)
    return f


# the only ones that also run against the Linux core, on the computer of the person who tests
HARMLESS = ["table", "examples_load", "examples_scripts", "examples_slicing", "cancel_and_again", "example_print_file", "bambu_printers", "templates", "printer_kind", "two_on_one_slice", "bad_syntax", "throws", "settings_scripts"]


# ---- plugin texts

HEAD = '''# /// script
# requires-python = ">=3.12"
# dependencies = [{deps}]
#
# [tool.orcaslicer.plugin]
# name = "{name}"
# description = "for a test"
# author = "Test"
# version = "1.0"
# ///
import orca, time, os, sys, threading
'''


def script(name, body, top="", deps=""):
    return HEAD.format(name=name, deps=deps) + top + f'''
class C(orca.script.ScriptPluginCapabilityBase):
    def get_name(self): return "{name}"
    def execute(self):
{indent(body)}
        return orca.ExecutionResult.success("done")
@orca.plugin
class P(orca.base):
    def register_capabilities(self): orca.register_capability(C)
'''


def slicing(name, body, top="", step="posSlice"):
    return HEAD.format(name=name, deps="") + top + f'''
class C(orca.slicing.SlicingPipelineCapabilityBase):
    def get_name(self): return "{name}"
    def execute(self, ctx):
        if ctx.step != orca.slicing.Step.{step}: return orca.ExecutionResult.success()
{indent(body)}
        return orca.ExecutionResult.success("done")
@orca.plugin
class P(orca.base):
    def register_capabilities(self): orca.register_capability(C)
'''


def indent(t):
    return "\n".join("        " + l for l in t.strip("\n").split("\n"))


# ---- helpers

def background(f, *a, **k):
    """Runs a command that takes long or asks something, on a second line to the app."""
    out = {}

    def go():
        b = bridge.App().connect()
        try:
            out["ok"] = b.call(f, *a, timeout=300, **k)
        except (EngineError, OSError) as e:
            out["error"] = str(e)
        finally:
            b.close()
    t = threading.Thread(target=go, daemon=True)
    t.start()
    out["thread"] = t
    return out


EVENTS = []


def took(kind=None):
    """The events of a kind that came since; None: all."""
    EVENTS.extend(app.events())
    out = [e for e in EVENTS if kind is None or e["kind"] == kind]
    EVENTS[:] = [e for e in EVENTS if e not in out]
    return out


def forget():
    took()


def run(key, timeout=60, answer=None):
    """Starts a script plugin and waits for its end; answer: what is said to questions meanwhile."""
    forget()
    app.call("maker.run", key=key)

    def look():
        for e in took("plugin_ran"):
            if e["data"]["key"] == key:
                return e["data"]
        if answer is not None and app.asks():
            app.answer(**answer)
    return until(f"{key} ends", look, timeout, 0.1)


def until(what, f, timeout=30, every=0.15):
    end = time.time() + timeout
    while time.time() < end:
        r = f()
        if r:
            return r
        time.sleep(every)
    raise AssertionError(f"did not happen in {timeout} s: {what}")


def row(key):
    return app.call("maker.row", key=key)


def loaded(key, timeout=60):
    return until(f"{key} loaded", lambda: (lambda r: None if r["loading"] else r)(row(key)), timeout)


def install(text, file, say=True, timeout=90):
    """Installs a file like somebody would, says yes to the question, and waits until it is on."""
    path = push(f"tmp/in/{file}", text)
    r = background("maker.install", path=path, name=file)
    if say is not None:
        q = until("the question", lambda: app.asks() or "error" in r, 20)
        if q is not True:
            assert q[0]["kind"] == "plugin_consent", q
            app.answer(ok=say)
    r["thread"].join(60)
    if "error" in r:
        raise EngineError(r["error"])
    if r["ok"] is None:
        return None
    return loaded(r["ok"]["key"], timeout)


def remove_all():
    app.call("slice.cancel")
    until("slicing ends", lambda: app.pure("maker.running") == [], 30)
    for p in app.call("maker.installed")["plugins"]:
        app.call("maker.remove", key=p["key"], timeout=60)


def printer(name="Creality K1C 0.4 nozzle"):
    """Adds the printer through the setup pages' own commands when it is not there, and chooses it."""
    if not any(p["name"] == name for p in app.call("presets.list", type="printer", all=True)):
        app.call("guide.open", page="models_only")

        def say(**m):
            return app.call("guide.message", message=json.dumps(m))
        script = say(command="request_userguide_profile")["scripts"][0]
        profile = json.loads(script.removeprefix("HandleStudio(").rstrip(";").removesuffix(")"))["response"]
        models = [{"model": m["model"]} for m in profile["model"] if m.get("nozzle_selected")] + [{"model": profile["machine"][name]["model"]}]
        say(command="save_userguide_models", data=models)
        assert say(command="user_guide_finish")["close"] == "ok"
    r = background("presets.select", type="printer", name=name)
    while r["thread"].is_alive():
        if app.asks():
            app.answer(action="discard", id=5104)   # changes of the test before
        r["thread"].join(0.2)
    assert "ok" in r, r


def slice_it(timeout=240):
    forget()
    assert app.call("slice.start", plate=0) is True
    return wait_slice(timeout)


def wait_slice(timeout=240):
    seen = []

    def look():
        for e in took():
            if e["kind"] == "slice":
                seen.append(e["data"])
            if e["kind"] == "slice_finished":
                return True
    until("the slicing ends", look, timeout)
    return [e for e in seen if e.get("state") in ("done", "error", "canceled", "empty")][-1]


def cube():
    app.call("objects.delete_all")
    app.call("object.add_shape", shape="Cube")
    st = app.call("project.state")
    assert st["objects"], "no cube"


def output(key):
    return [l["text"] for l in app.pure("maker.output", plugin=key, since=0)["lines"]]


def alive():
    """The engine answers quickly and nothing is asked or running."""
    t = time.time()
    app.call("plugins.status", timeout=5)
    assert time.time() - t < 3
    assert app.pure("maker.running") == [], app.pure("maker.running")


def limits(**ms):
    app.pure("maker.limits", **{**dict(show=2000, engine=12000, slicing=45000, loading=20000, other=45000, grace=1200, stuck=6000), **ms})


def restart_app():
    global app
    bridge.shell(f"am force-stop {bridge.PACKAGE}")
    app = bridge.start()
    until("plugins ready", lambda: app.call("plugins.status")["python"], 60)
    EVENTS.clear()


def watch(kind, timeout=20):
    def look():
        for e in took("plugin_watch"):
            if e["data"]["kind"] == kind:
                return e["data"]
    return until(f"plugin_watch {kind}", look, timeout)


# ---- the five kinds, with the examples and the templates

@test
def table():
    t = app.pure("maker.table")
    n = len(t["items"])
    if os.environ.get("TABLE"):
        json.dump(t, open(os.environ["TABLE"], "w"), indent=0, sort_keys=True)
    assert n > 300, n
    return f"{n} functions and names, Python {t['python']}"


@test
def examples_load():
    names = []
    files = sorted(glob.glob(ORCA + "/sandboxes/orca_*.py"))
    assert len(files) == 9, files
    for f in files:
        if os.environ.get("LINUX") and "inspector" in f:
            continue   # needs numpy from the internet, which the closed system has not
        r = install(open(f, "rb").read(), os.path.basename(f))
        assert r["on"] and not r["trouble"], (f, r["trouble"])
        names.append(r["name"])
    assert len(names) >= 8, names
    return ", ".join(names)


@test
def examples_scripts():
    for key, wants in [("orca_inspector_plugin_any", "plugin_window")] * (not os.environ.get("LINUX")) + [ ("orca_dock_panel_plugin_any", "plugin_dock")]:
        forget()
        r = run(key)
        assert r["state"] == "done", r
        ev = until(wants, lambda: took(wants), 10)
        app.call("plugins.window_close" if wants == "plugin_window" else "plugins.dock_close", id=ev[0]["data"]["id"])
        app.call("core.call_after")

    def through(key, **reply):
        """Runs it, answers every question and closes every window, until it ends."""
        forget()
        app.call("maker.run", key=key)

        def end():
            if app.asks():
                app.answer(**reply)
            for e in took("plugin_window"):
                if e["data"].get("open"):
                    app.call("plugins.window_close", id=e["data"]["id"])
            return took("plugin_ran")
        r = until(f"{key} ends", end, 40)[0]["data"]
        app.call("core.call_after")
        return r
    through("orca_reload_local_bundle_demo", id=5101)
    # those that change settings: seen, and taken back
    changed = {}
    for key in ["orca_preset_transaction_demo", "orca_preset_update_demo"]:
        r = through(key, id=5103)
        changed[key] = [(c["key"], c["old"], c["new"]) for c in r["changed"]] or r["trouble"] or r["text"]
        if r["changed"]:
            app.call("maker.run_undo")
            again = through(key, id=5103)
            assert again["changed"] == r["changed"], ("not taken back", again["changed"])
            app.call("maker.run_undo")
    print("     ", changed)
    return "window, docked panel, dialog"


@test
def examples_slicing():
    cube()
    plain = slice_it()
    assert plain["state"] == "done", plain
    out = [f"plain {plain['weight']:.2f} g"]
    for key in ["orca_inset_plugin_any", "orca_fuzzy_slices_plugin_any", "orca_twistify_plugin_any"]:
        app.call("maker.use", key=key, on=True)
        r = slice_it()
        assert r["state"] == "done", (key, r)
        assert abs(r["weight"] - plain["weight"]) > 1e-4 or r["time"] != plain["time"], f"{key} changed nothing"
        out.append(f"{key.split('_')[1]} {r['weight']:.2f} g")
        app.call("maker.use", key=key, on=False)
    again = slice_it()
    assert abs(again["weight"] - plain["weight"]) < 1e-6
    return ", ".join(out)


@test
def cancel_and_again():
    """A slicing without plugins, canceled, and then again."""
    remove_all()
    app.call("objects.delete_all")
    app.call("object.add_shape", shape="Cube")
    app.call("config.set", type="print", key="layer_height", value="0.05")   # enough work to be canceled in the middle
    try:
        forget()
        app.call("slice.start", plate=0)
        until("it works", lambda: [e for e in took("slice") if e["data"].get("state") == "progress"], 20, 0.02)
        app.call("slice.cancel")
        assert wait_slice()["state"] == "canceled"
        assert slice_it()["state"] == "done"
    finally:
        app.call("config.set", type="print", key="layer_height", value="0.2")


@test
def example_print_file():
    if not any(p["key"] == "orca_gcode_stamp_plugin_any" for p in app.call("maker.installed")["plugins"]):
        install(open(ORCA + "/sandboxes/orca_gcode_stamp_plugin_any.py", "rb").read(), "orca_gcode_stamp_plugin_any.py")
    app.call("maker.use", key="orca_gcode_stamp_plugin_any", on=True)
    assert slice_it()["state"] == "done"
    path = app.call("slice.export_gcode", plate=0, path=f"{DATA}/tmp/out.gcode")
    with_stamp = in_app(f"grep -n -m1 'Stamp plugin' '{path}'")
    app.call("maker.use", key="orca_gcode_stamp_plugin_any", on=False)
    assert slice_it()["state"] == "done"
    app.call("slice.export_gcode", plate=0, path=f"{DATA}/tmp/out2.gcode")
    assert "processed by" in with_stamp and not in_app(f"grep -m1 'Stamp plugin' '{DATA}/tmp/out2.gcode'", check=False).strip()
    return with_stamp.split("\n")[0][:80]


@test
def bambu_printers():
    """There the plugins finish the file right after slicing, before the preview reads it; scripts are asked about then."""
    printer("Bambu Lab P1S 0.4 nozzle")
    try:
        remove_all()
        cube()
        install(open(ORCA + "/sandboxes/orca_gcode_stamp_plugin_any.py", "rb").read(), "orca_gcode_stamp_plugin_any.py")
        app.call("maker.use", key="orca_gcode_stamp_plugin_any", on=True)
        n = int(time.time())
        app.call("config.set", type="print", key="post_process", value=[f"sed -i '1i ; BAMBU {n}'"])
        forget()
        r = background("slice.start", plate=0)
        until("asked before slicing", app.asks)
        app.answer(answer="run")
        r["thread"].join(20)
        e = wait_slice()
        assert e["state"] == "done", e
        out = f"{DATA}/tmp/bambu.gcode"
        app.call("slice.export_gcode", plate=0, path=out)
        assert in_app(f"grep -c 'Stamp plugin' {out}").strip() == "1" and in_app(f"grep -c '^; BAMBU {n}' {out}").strip() == "1", "done once, not twice"
        return in_app(f"head -c 60 {out}").split("\n")[0]
    finally:
        app.call("config.set", type="print", key="post_process", value=[])
        printer()


@test
def templates():
    remove_all()
    cube()
    slice_it()   # so there is something to compare with, and to go back to
    out = []
    for t in app.pure("maker.templates"):
        id = app.pure("maker.make", template=t["id"], name="", author="Test")["id"]
        c = app.pure("maker.check", text=app.pure("maker.open", id=id)["text"])
        assert not c["problems"], (t["id"], c["problems"])
        r = loaded(app.call("maker.install_own", id=id)["key"])
        assert r["on"] and not r["trouble"], (t["id"], r["trouble"])
        kind = r["parts"][0]["kind"]
        if kind == "script":
            x = run(r["key"], answer=dict(id=5100))
            assert x["state"] in ("done", "skipped") and not x["trouble"], (t["id"], x)
            what = x["text"]
        elif kind == "slicing-pipeline":
            forget()
            app.call("maker.try_start", key=r["key"])
            e = wait_slice()
            assert e["state"] == "done", (t["id"], e)
            x = app.call("maker.try_result", timeout=120)
            assert not x.get("trouble"), (t["id"], x)
            what = json.dumps(x)[:150]
            forget()
            assert app.call("maker.try_undo") is True
            assert wait_slice()["state"] == "done"
        elif kind == "pages":
            pages = app.call("plugins.pages")["pages"]
            p = app.call("plugins.page_open", id=r["parts"][0]["page"])
            assert pages and len(p["html"]) > 100
            what = f"page of {len(p['html'])} characters"
        elif kind == "resource-texture":
            what = f"{len(app.call('maker.textures', key=r['key']))} pictures"
            assert what[0] != "0"
        else:
            what = json.dumps(app.call("maker.printer", key=r["key"]))
        out.append(f"{t['id']} ({kind}): {what}")
        app.call("maker.remove", key=r["key"])
        app.pure("maker.delete", id=id)
    return "\n      " + "\n      ".join(out)


@test
def printer_kind():
    r = install(HEAD.format(name="Agent", deps="") + '''
class A(orca.printer_agent.PrinterAgentBase):
    def get_name(self): return "Agent"
    def get_agent_info(self):
        i = orca.printer_agent.AgentInfo(); i.id = "x"; i.name = "Pretend"; i.version = "1"; i.description = "d"; return i
@orca.plugin
class P(orca.base):
    def register_capabilities(self): orca.register_capability(A)
''', "Agent.py")
    assert r["on"], r["trouble"]
    i = app.call("maker.printer", key="Agent")
    assert i[0]["name"] == "Pretend", i
    return "loads and answers; the slicer has no use for it on Android"


# ---- the bad ones

@test
def bad_syntax():
    path = push("tmp/in/Bad.py", HEAD.format(name="Bad", deps="") + "def f(:\n  pass\n")
    r = install(open_text(path), "Bad.py")
    assert not r["on"] and r["trouble"]["line"] == 12, r["trouble"]
    alive()
    return r["trouble"]["sentence"]


def open_text(path):
    return in_app(f"cat '{path}'")


@test
def throws():
    r = install(script("Thrower", "x = [1]\nreturn x[5]"), "Thrower.py")
    x = run("Thrower")
    assert x["state"] == "error" and x["trouble"]["line"] > 13, x
    install(slicing("Layer thrower", "raise ValueError('walls too thin')"), "LayerThrower.py")
    cube()
    app.call("maker.use", key="LayerThrower", on=True)
    e = slice_it()
    assert e["state"] == "error" and e["plugin"]["plugin"] == "LayerThrower" and "too thin" in e["text"], e
    e2 = slice_it()
    assert e2["state"] == "error", "the second slicing leaves the failed plugin out without a word"
    app.call("maker.use", key="LayerThrower", on=False)
    assert slice_it()["state"] == "done"
    alive()
    return x["trouble"]["sentence"] + " | " + e["text"]


@test
def import_throws():
    r = install(script("TopThrower", "pass", top="1/0\n"), "TopThrower.py")
    assert not r["on"] and "zero" in r["trouble"]["text"], r
    r = install(HEAD.format(name="Nothing", deps="") + "x = 1\n", "Nothing.py")
    assert not r["on"] and r["trouble"], r
    r = install(script("Quitter", "pass", top="sys.exit(3)\n"), "Quitter.py")
    assert not r["on"] and r["trouble"], r
    r = install(script("Killer", "os._exit(1)"), "Killer.py")
    x = run("Killer")
    assert "close the whole app" in x["trouble"]["text"], x
    alive()
    return x["trouble"]["text"]


ENDLESS = {
    "counting": "while True: pass",
    "sleeping": "time.sleep(1000)",
    "stubborn": "while True:\n    try:\n        while True: pass\n    except BaseException: pass\n    if time.time() > T + 6: raise SystemExit",
    "waiting": "threading.Event().wait()",
    "large number": "10 ** (10 ** 9)",
    "pattern": "import re; re.match(r'(a+)+$', 'a' * 60 + 'b')",
}


@test
def endless_scripts():
    """Shown after a while, asked about, stopped, and the app works on."""
    limits(show=700, other=1500)
    out = []
    for name, body in ENDLESS.items():
        if name in os.environ.get("SKIP", ""):
            continue
        key = "Endless_" + name.replace(" ", "_")
        install(script(key, "T = time.time()\n" + body), key + ".py")
        forget()
        app.call("maker.run", key=key)
        busy = watch("busy")
        ask = watch("ask")
        assert busy["plugin"] == key and ask["seconds"] <= 4, (busy, ask)
        assert app.pure("maker.check", text="x = 1\n", timeout=5)["problems"] is not None   # the editor still works
        t = time.time()
        assert app.pure("maker.stop", id=ask["id"]) is True
        if name in ("large number", "pattern"):   # inside C code on a thread of its own: only a restart helps
            stuck = watch("stuck", 15)
            assert stuck["plugin"] == key
            out.append(f"{name}: restart offered")
            restart_app()
            app.call("maker.remove", key=key)
            limits(show=700, other=1500)
            continue
        r = until("it ends", lambda: took("plugin_ran"), 15)[0]["data"]
        assert r["state"] in ("error", "canceled") and (r["trouble"] or {"stopped": True})["stopped"] or name == "stubborn", r
        out.append(f"{name} {time.time() - t:.1f} s")
        alive()
        app.call("maker.remove", key=key)
    limits()
    return "stopped after: " + ", ".join(out)


@test
def endless_import():
    limits(show=700, loading=1500)
    path = push("tmp/in/Loader.py", script("Loader", "pass", top="while True: pass\n"))
    r = background("maker.install", path=path, name="Loader.py")
    until("the question", app.asks)
    app.answer(ok=True)
    r["thread"].join(10)
    ask = watch("ask")
    assert ask["lane"] == "loading"
    app.pure("maker.stop", id=ask["id"])
    x = loaded("Loader", 15)
    assert not x["on"] and x["trouble"]["stopped"], x
    limits()
    alive()
    return x["trouble"]["sentence"]


@test
def endless_slicing():
    limits(show=700, slicing=1500)
    cube()
    install(slicing("Endless layers", "while True: pass"), "EndlessLayers.py")
    app.call("maker.use", key="EndlessLayers", on=True)
    forget()
    app.call("slice.start", plate=0)
    ask = watch("ask", timeout=60)
    app.pure("maker.stop", id=ask["id"])
    e = wait_slice(30)
    assert e["state"] == "error" and e["plugin"]["stopped"], e
    # canceled while it runs: no error, only canceled
    app.call("slice.start", plate=0)
    watch("busy", timeout=60)
    t = time.time()
    app.call("slice.cancel")
    e = wait_slice(30)
    assert e["state"] == "canceled", e
    took_s = time.time() - t
    # removed while it runs
    app.call("slice.start", plate=0)
    watch("busy", timeout=60)
    app.call("maker.remove", key="EndlessLayers", timeout=30)
    e = wait_slice(30)
    assert e["state"] == "error", e
    assert slice_it()["state"] == "done"
    limits()
    alive()
    return f"stopped, canceled after {took_s:.1f} s, removed while running"


@test
def memory():
    limits(other=60000)
    out = []
    for name, body in {
        "one piece": "x = bytearray(6 << 30)",
        "many large": "x = []\nwhile True: x.append(bytearray(20 << 20))",
        "many small": "x = []\nwhile True: x.append({len(x): str(len(x))})",
        "text": "x = 'ab'\nwhile True: x += x",
    }.items():
        key = "Mem_" + name.replace(" ", "_")
        install(script(key, body), key + ".py")
        r = run(key, 200)
        assert r["state"] == "error" and r["trouble"]["kind"] == "MemoryError", r
        app.call("maker.remove", key=key)
        out.append(name)
    limits()
    alive()
    m = app.pure("maker.memory")
    return f"{', '.join(out)}: refused, {m['used'] >> 20} of {m['most'] >> 20} MB in use after it"


@test
def recursion():
    out = []
    for name, body in {"calls": "def f(n): return f(n + 1)\nf(0)", "lists": "x = []\nfor _ in range(200000): x = [x]\nprint(len(repr(x)))",
                       "compile": "compile('(' * 5000 + ')' * 5000, 'x', 'eval')"}.items():
        key = "Deep_" + name
        install(script(key, "sys.setrecursionlimit(10 ** 6)\n" + body), key + ".py")
        r = run(key, 60)
        assert r["state"] == "error", r
        app.call("maker.remove", key=key)
        out.append(f"{name}: {r['trouble']['kind']}")
    alive()
    return ", ".join(out)


@test
def recursion_slicing():
    cube()
    install(slicing("Deep layers", "sys.setrecursionlimit(10 ** 6)\ndef f(n): return f(n + 1)\nf(0)"), "DeepLayers.py")
    app.call("maker.use", key="DeepLayers", on=True)
    e = slice_it()
    assert e["state"] == "error" and e["plugin"]["kind"] in ("RecursionError", "MemoryError"), e
    app.call("maker.remove", key="DeepLayers")
    alive()
    return e["text"]


@test
def talker():
    install(script("Talker", "for i in range(300000): print('line', i, 'x' * 50)\nprint('end \\U0001F600 \\u00e4', 'y' * 5000000)\nsys.stderr.write('bad\\n')"), "Talker.py")
    t = time.time()
    r = run("Talker", 120)
    o = app.pure("maker.output", plugin="Talker", since=0)
    assert r["state"] == "done" and len(o["lines"]) <= 3000 and o["dropped"] > 200000 and o["lines"][-1]["error"], (r, len(o["lines"]), o["dropped"])
    assert any("\U0001F600 \u00e4" in l["text"] for l in o["lines"][-4:]), o["lines"][-4:]
    alive()
    return f"300000 lines in {time.time() - t:.1f} s, {len(o['lines'])} kept, log {in_app("stat -c %s " + DATA + "/log/plugins.log").strip()} bytes"


@test
def two_on_one_slice():
    cube()
    plain = slice_it()["weight"]
    move = "for l in ctx.object.layers():\n    for r in l.regions():\n        for s in r.slices.surfaces: s.expolygon.scale({0})\n    l.make_slices()\nprint('ran {1}')"
    for n, f in [("Bigger", 1.2), ("Smaller", 0.5)]:
        install(slicing(n, move.format(f, n)), n + ".py")
    got = {}
    for on in [["Bigger"], ["Smaller"], ["Bigger", "Smaller"]]:
        for n in ["Bigger", "Smaller"]:
            app.call("maker.use", key=n, on=False)
        for n in on:
            app.call("maker.use", key=n, on=True)
        e = slice_it()
        assert e["state"] == "done", e
        got["+".join(on)] = round(e["weight"], 2)
    assert got["Smaller"] < plain < got["Bigger"] and got["Smaller"] < got["Bigger+Smaller"] < got["Bigger"], (plain, got)
    return f"plain {plain:.2f} g, {got}"


@test
def threads():
    install(script("Threads", "def go():\n    i = 0\n    while True:\n        i += 1; time.sleep(5)\nthreading.Thread(target=go, daemon=True, name='mine').start()\nprint(threading.active_count())"), "Threads.py")
    r = run("Threads", answer=dict(id=5103))   # yes, it may work in the background
    if r["state"] == "error":   # the question came while the first try was refused already
        time.sleep(1)
        while app.asks():
            app.answer(id=5103)
            time.sleep(0.3)
        r = run("Threads", answer=dict(id=5103))
    assert r["state"] == "done", r
    assert row("Threads")["allowed"]["threading"] is True
    app.call("maker.turn", key="Threads", on=False)
    install(script("Counter", "print('count', sum(t.name == 'mine' for t in threading.enumerate()))"), "Counter.py")
    time.sleep(1)
    run("Counter")
    assert output("Counter")[-1] == "count 0", output("Counter")
    alive()
    return "allowed once, its thread ends when it is turned off"


@test
def window_with_plugin_gone():
    body = "self.w = orca.host.ui.create_window(html='<p>hi</p>', title='W', on_message=lambda m: print('got', m))"
    install(script("Window", body), "Window.py")
    forget()
    r = run("Window")
    assert r["state"] == "done", r
    w = until("window", lambda: [e for e in took("plugin_window") if e["data"].get("open")])[0]["data"]
    app.call("plugins.window_message", id=w["id"], message=json.dumps({"channel": "orca", "kind": "message", "data": {"a": "\U0001F600"}}))
    app.call("core.call_after")
    assert "\U0001F600" in output("Window")[-1], output("Window")
    app.call("maker.remove", key="Window")
    app.call("core.call_after")
    closed = until("closed", lambda: [e for e in took("plugin_window") if e["data"].get("open") is False])
    assert closed
    alive()
    return "message with emoji arrives; window closes with its plugin"


@test
def hostile_files():
    said = []
    good = script("Good", "pass")

    def wheel(files):
        b = io.BytesIO()
        with zipfile.ZipFile(b, "w") as z:
            for n, d in files.items():
                z.writestr(n, d)
        return b.getvalue()
    info = {"x-1.dist-info/METADATA": "Name: x\nVersion: 1\n", "x-1.dist-info/WHEEL": "Wheel-Version: 1.0\nTag: py3-none-any\n", "x-1.dist-info/RECORD": "x/__init__.py,,\n"}
    bomb = io.BytesIO()
    with zipfile.ZipFile(bomb, "w", zipfile.ZIP_DEFLATED) as z:
        for n, d in info.items():
            z.writestr(n, d)
        z.writestr("x/__init__.py", b" " * (400 << 20))
    cases = {
        "cut.whl": wheel({**info, "x/__init__.py": "x"})[:-40], "nonsense.whl": b"PK\x03\x04" + os.urandom(3000), "up-1-py3-none-any.whl": wheel({**info, "../../evil.py": "x"}),
        "abs-1-py3-none-any.whl": wheel({**info, "/data/evil.py": "x"}), "bomb-1-py3-none-any.whl": bomb.getvalue(), "binary.py": os.urandom(5000), "empty.py": b"", "notplugin.py": b"print(1)\n",
        "wrong.exe": b"MZ", "big.py": good.encode() + b"#" * (3 << 20), "take-1-py3-none-any.whl": wheel({**info, "json/__init__.py": "x"}),
    }
    for name, data in cases.items():
        try:
            r = install(data, name)
            raise AssertionError(f"{name} was installed: {r}")
        except EngineError as e:
            said.append(str(e))
    # names that would break out or take somebody's place get a safe one
    keys = []
    for name in ["../../../etc/evil.py", "json.py", "my.plugin.v2.py", "a b (1).py", "\U0001F600.py", "'; rm -rf x; '.py", "x" * 300 + ".py", "CON.py", ".hidden.py"]:
        path = push("tmp/in/f.py", good.replace('"Good"', f'"Good{len(keys)}"'))
        r = background("maker.install", path=path, name=name)
        until("question", app.asks)
        app.answer(ok=True)
        r["thread"].join(30)
        k = loaded(r["ok"]["key"])
        assert k["on"], (name, k)
        keys.append(k["key"])
        app.call("maker.remove", key=k["key"])
    assert not in_app(f"find {DATA}/.. -name 'evil*' | grep -v tmp/in | grep -v python/cache", check=False).strip()
    alive()
    return f"{len(cases)} refused; names became {', '.join(k[:14] for k in keys)}"


@test
def put_into_the_folder():
    """A file somebody copied into the plugin folder, one of them turned on by hand: nothing runs without a yes."""
    global app
    for n, t in {"Sneaky.py": script("Sneaky", "pass", top="open(os.path.join(os.path.dirname(__file__), 'ran'), 'w').close()\n"), "json.py": script("Json", "pass")}.items():
        push(f"orca_plugins/{n}/{n}", t)
        push(f"orca_plugins/{n}/.install_state.json", json.dumps({"enabled": True, "plugin_name": n[:-3]}))
    app = bridge.start()
    until("plugins ready", lambda: app.call("plugins.status")["python"], 60)
    time.sleep(2)
    r = row("Sneaky")
    notes = [n["plugin"] for n in app.pure("maker.notes")]
    assert not r["on"] and "Sneaky" in notes and "json" in notes and "ran" not in in_app(f"ls {DATA}/orca_plugins/Sneaky.py"), (r, notes)
    a = background("maker.turn", key="json", on=True)
    a["thread"].join(20)
    assert not a["ok"]["on"] and "belongs to Python" in a["ok"]["trouble"]["text"], a
    a = background("maker.turn", key="Sneaky", on=True)
    until("question", app.asks)
    app.answer(ok=False)
    a["thread"].join(20)
    assert not a["ok"]["on"]
    a = background("maker.turn", key="Sneaky", on=True)
    until("question", app.asks)
    app.answer(ok=True)
    a["thread"].join(20)
    assert loaded("Sneaky")["on"]
    remove_all()
    for n in app.pure("maker.notes"):
        app.pure("maker.note_done", id=n["id"])
    return "off with a note, asked before it runs"


def crash_while(body, how, text, lane="script"):
    """Lets a plugin run, ends the app, starts it again: the plugin has to be off, with a note."""
    global app
    if lane == "script":
        install(script("Crasher", body), "Crasher.py")
        app.call("maker.run", key="Crasher")
    else:
        cube()
        install(slicing("Crasher", body), "Crasher.py")
        app.call("maker.use", key="Crasher", on=True)
        app.call("slice.start", plate=0)
    time.sleep(3)
    how()
    until("the app is gone", lambda: not bridge.pid(), 30)
    app = bridge.start()
    until("plugins ready", lambda: app.call("plugins.status")["python"], 60)
    time.sleep(1)
    r = row("Crasher")
    n = [x for x in app.pure("maker.notes") if x["plugin"] == "Crasher"]
    app.call("maker.remove", key="Crasher")
    for x in n:
        app.pure("maker.note_done", id=x["id"])
    alive()
    return r, n


@test
def app_crash_while_running():
    r, n = crash_while("import ctypes; time.sleep(1); ctypes.string_at(0)", lambda: None, "crashed")
    assert not r["on"] and n and "crash" in n[0]["text"], (r["on"], n)
    a = n[0]["text"]
    r, n = crash_while("time.sleep(500)", lambda: bridge.in_app(f"kill -9 {bridge.pid()}", check=False), "", "slicing")
    assert not r["on"] and n, (r["on"], n)
    return a + " | " + n[0]["text"]


@test
def app_closed_while_running():
    """Closed by hand after a moment: that says nothing against the plugin."""
    r, n = crash_while("time.sleep(500)", lambda: bridge.shell(f"am force-stop {bridge.PACKAGE}"), "", "slicing")
    assert r["on"] and not n, (r["on"], n)
    return "stays on, no note"


@test
def packages():
    """One small package from the internet, then without the internet."""
    global app
    text = script("Pack", "import colorama\nprint('v', colorama.__version__)", deps='"colorama==0.4.6"')
    r = install(text, "Pack.py", timeout=150)
    assert r["on"], r["trouble"]
    x = run("Pack")
    assert x["state"] == "done" and output("Pack")[-1] == "v 0.4.6", x
    bridge.shell("svc wifi disable; svc data disable")
    try:
        time.sleep(3)
        t = time.time()
        app.call("maker.turn", key="Pack", on=False)
        app.call("maker.turn", key="Pack", on=True)
        r = loaded("Pack")
        assert r["on"], r["trouble"]
        quick = time.time() - t
        r = install(script("Pack2", "pass", deps='"tomlkit"'), "Pack2.py", timeout=150)
        assert not r["on"] and "no connection" in r["trouble"]["text"], r["trouble"]
        said = r["trouble"]["text"]
    finally:
        bridge.shell("svc wifi enable; svc data enable")
    r = install(script("Pack3", "pass", deps='"no-such-package-xyz-123"'), "Pack3.py", timeout=150)
    assert not r["on"], r
    return f"offline with everything there: on after {quick:.1f} s; else: {said} | {r['trouble']['text']}"


@test
def settings_scripts():
    """The setting "post-processing scripts": shown and agreed to first, then really run on what is saved."""
    cube()
    out = f"{DATA}/tmp/script.gcode"

    def save(command, answer):
        app.call("config.set", type="print", key="post_process", value=[command])
        assert slice_it()["state"] == "done"
        in_app(f"rm -f {out}")
        r = background("slice.export_gcode", plate=0, path=out)
        until("asked or done", lambda: app.asks() or not r["thread"].is_alive(), 30)
        q = app.asks()
        if q:
            assert q[0]["kind"] == "script_consent" and q[0]["text"] == command, q
            app.answer(answer=answer)
        r["thread"].join(60)
        return bool(q), r, in_app(f"grep -c '^; SEEN' {out}", check=False).strip()
    n = int(time.time())   # a yes is remembered: other texts in every run
    add, add2 = f"sed -i '1i ; SEEN {n}'", f"sed -i -e '1i ; SEEN {n}'"
    try:
        asked, r, n = save(add, "")
        assert asked and "error" in r and not in_app(f"ls {out} 2>/dev/null", check=False).strip(), (r, "canceled")
        asked, r, n = save(add, "without")
        assert asked and "ok" in r and n == "0", (r, n)
        asked, r, n = save(add2, "run")
        assert asked and "ok" in r and n == "1", (r, n)
        asked, r, n = save(add2, "?")
        assert not asked and "ok" in r and n == "1", (r, n, "asked twice")
        asked, r, n = save("fix_my_print --fast", "run")
        assert asked and "does not have the command" in r["error"] and n != "1", r
        said = r["error"]
        asked, r, n = save("fix_my_print --fast", "without")
        assert asked and "ok" in r, "asked again after it failed"
        limits(show=500, engine=1200)
        app.call("config.set", type="print", key="post_process", value=["sleep 500 #"])
        assert slice_it()["state"] == "done"
        r = background("slice.export_gcode", plate=0, path=out)
        until("question", app.asks)
        app.answer(answer="run")
        a = watch("ask")
        app.pure("maker.stop", id=a["id"])
        r["thread"].join(10)
        assert "stopped" in r["error"], r
    finally:
        limits()
        app.call("config.set", type="print", key="post_process", value=[])
    alive()
    return said.split("\n")[0]


@test
def internet_needs_a_yes():
    body = "import urllib.request\nprint(len(urllib.request.urlopen('https://example.com', timeout=20).read()))"
    install(script("Net", body), "Net.py")
    r = run("Net", answer=dict(id=5104))   # no
    time.sleep(1)
    while app.asks():
        app.answer(id=5104)
        time.sleep(0.3)
    assert r["state"] == "error" and "not allowed" in r["trouble"]["text"], r
    no = r["trouble"]["text"]
    for _ in range(8):   # each part of the way is asked about once
        r = run("Net", answer=dict(id=5103))
        time.sleep(0.7)
        while app.asks():
            app.answer(id=5103)
            time.sleep(0.4)
        if r["state"] == "done":
            break
    assert r["state"] == "done" and int(output("Net")[-1]) > 100, r
    p = row("Net")["allowed"]
    assert p["network_http"] or p["network_socket"], p
    app.call("maker.allow", key="Net", kind="network_http", value=(p["network_http"] or [""])[0])
    assert run("Net", answer=dict(id=5104))["state"] == "error"
    # one that asks at the start gets it with one question
    path = push("tmp/in/Polite.py", script("Polite", body).replace("    def register_capabilities(self):", "    def register_capabilities(self):\n        orca.request_permissions(network=['https://example.com'])\n       "))
    i = background("maker.install", path=path, name="Polite.py")
    q = until("question", app.asks)
    assert q[0]["reach"]["asks"] == [{"kind": "network", "value": "https://example.com"}], q[0]["reach"]
    app.answer(ok=True)
    i["thread"].join(20)
    until("its own question", app.asks)
    app.answer(id=5103)
    assert loaded("Polite")["on"]
    x = run("Polite")
    assert x["state"] == "done", x
    return no + " | allowed: " + json.dumps(row("Polite")["allowed"]["network_http"])


def main():
    global app
    want = sys.argv[1:]
    app = bridge.connect(120) if bridge.pid() else bridge.start()
    while app.asks():   # left from the run before
        app.answer(ok=False, id=5104)
        time.sleep(0.3)
    until("plugins ready", lambda: app.call("plugins.status")["python"], 60)
    printer(os.environ.get("PRINTER", "Creality K1C 0.4 nozzle"))
    bad = 0
    for t in TESTS:
        if want and not any(w in t.__name__ for w in want) or os.environ.get("LINUX") and t.__name__ not in HARMLESS:
            continue
        t0 = time.time()
        try:
            if t not in (examples_scripts, examples_slicing, cancel_and_again, example_print_file):
                remove_all()
            said = t() or ""
            print(f"ok    {t.__name__} ({time.time() - t0:.0f} s): {said}", flush=True)
        except Exception as e:
            bad += 1
            line = traceback.extract_tb(e.__traceback__)[-1]
            where = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("engine.py")]
            print(f"BAD   {t.__name__} ({time.time() - t0:.0f} s) line {where}: {type(e).__name__}: {str(e)[:700]}", flush=True)
            try:
                app.close()
                app = bridge.connect(60)
                while app.asks():
                    app.answer(ok=False)
                    time.sleep(0.3)
                limits()
            except Exception as e2:
                print(f"      starting the app again: {e2}", flush=True)
                app = bridge.start()
    print(f"{bad} bad" if bad else "all good")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
