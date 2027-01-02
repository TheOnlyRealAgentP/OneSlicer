// Making plugins and watching over them. The thinking is done by the Rust crate pluginkit (work/orca/src/pluginkit): its
// commands are passed on as "maker.<name>". Here is only what needs Python or the slicer itself: what plugins print,
// raising the error that stops one, the table of functions, the exact mistake Python sees in a text, installing and
// running, and trying a slicing plugin on the plate and taking it back.
#include "PluginMaker.hpp"

#include <atomic>
#include <mutex>
#include <set>
#include <csignal>
#include <pthread.h>

#include <boost/algorithm/string.hpp>
#include <boost/filesystem.hpp>
#include <boost/format.hpp>
#include <boost/log/trivial.hpp>
#include <boost/nowide/fstream.hpp>

#include "Core.hpp"
#include "Host.hpp"
#include "Plater.hpp"
#include "Slicer.hpp"
#include "libslic3r/Exception.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Utils.hpp"
#include "libslic3r/format.hpp"
#include "libslic3r_version.h"
#include "slic3r/GUI/I18N.hpp"

#include <pybind11/embed.h>
#include "slic3r/plugin/PluginAuditManager.hpp"
#include "slic3r/plugin/PluginConfig.hpp"
#include "slic3r/plugin/PluginManager.hpp"
#include "slic3r/plugin/PythonInterpreter.hpp"
#include "slic3r/plugin/pluginTypes/printerAgent/PrinterAgentPluginCapability.hpp"
#include "slic3r/plugin/pluginTypes/resourceTexture/ResourceTexturePluginCapability.hpp"
#include "slic3r/plugin/pluginTypes/slicingPipeline/SlicingPipelinePluginCapability.hpp"

#include "pluginkit.h"

namespace fs = boost::filesystem;
namespace py = pybind11;
using namespace Slic3r;

namespace orca {
void presets_changed();   // Presets.cpp

namespace {

// ---- the Rust side

json pk(const std::string &cmd, const json &args = json::object())
{
    char *r = pk_call(cmd.c_str(), args.dump(-1, ' ', false, json::error_handler_t::replace).c_str());
    json  j = json::parse(r, nullptr, false);
    pk_free(r);
    if (j.is_discarded()) throw CommandError("maker." + cmd);
    if (j.contains("error")) throw CommandError(j["error"].get<std::string>());
    return j["ok"];
}

// "maker.color", "maker.save" ...: none of them touches the engine, so they answer while a plugin holds it
struct PassOn
{
    PassOn()
    {
        for (int i = 0; const char *name = pk_command(i); ++i)
            Core::add_pure_command(std::string("maker.") + name, [n = std::string(name)](const json &a) { return pk(n, a); });
    }
} s_pass_on;

// ---- stopping a plugin

thread_local bool        tl_slices = false;
thread_local std::vector<std::string> tl_running;   // the plugins on this thread, the inner one last
thread_local std::string tl_host, tl_output_name;   // what a script of the settings is told about where the file goes
thread_local std::string tl_last, tl_failed;   // the plugin that ran last on this thread, and the one that raised an error
std::uint64_t            g_engine_thread{0};   // Python's main thread
pthread_t                g_engine_pthread{};
std::atomic<int>         g_on_engine{0};       // steps into plugins on the engine thread right now
std::atomic<bool>        g_signal_sent{false};
PyObject                *g_stopped{nullptr};   // class PluginStopped(BaseException)

// takes back an interrupt that came too late: it must not hit the next plugin
void forget_interrupts()
{
    PythonGILState gil;
    if (!gil) return;
    PyObject *t = nullptr, *v = nullptr, *tb = nullptr;
    PyErr_Fetch(&t, &v, &tb);
    PyThreadState_SetAsyncExc((unsigned long) PyThread_get_thread_ident(), nullptr);
    if (PyThread_get_thread_ident() == g_engine_thread && g_signal_sent.exchange(false) && PyErr_CheckSignals() != 0) PyErr_Clear();
    PyErr_Restore(t, v, tb);
}

// the top of a plugin's file runs before it has parts
int lane_of(const std::string &part) { return PyThread_get_thread_ident() == g_engine_thread ? PK_ENGINE : tl_slices ? PK_SLICING : part.empty() ? PK_LOADING : PK_OTHER; }

std::uint64_t watch_begin(const std::string &plugin_key, const std::string &capability)
{
    const std::uint64_t me = PyThread_get_thread_ident();
    if (me == g_engine_thread && g_signal_sent) forget_interrupts();
    if (me == g_engine_thread) ++g_on_engine;
    tl_running.push_back(plugin_key);
    return pk_begin(plugin_key.c_str(), capability.c_str(), lane_of(capability), me);
}

void watch_end(std::uint64_t id)
{
    if (PyThread_get_thread_ident() == g_engine_thread) --g_on_engine;
    if (!tl_running.empty()) tl_running.pop_back();
    tl_last = PluginAuditManager::instance().current_plugin();   // still this one: it is set back after this call
    if (std::uncaught_exceptions() > 0) tl_failed = tl_last;
    if (pk_end(id) != 0) forget_interrupts();
}

void watch_pause() { pk_pause(PyThread_get_thread_ident()); }
void watch_resume() { pk_resume(PyThread_get_thread_ident()); }

// on a thread of its own (guard.rs): it waits here as long as the plugin does not let go of Python's lock
extern "C" void interrupt(std::uint64_t thread)
{
    if (!PythonInterpreter::instance().is_initialized() || !pk_must_stop(thread)) return;
    if (thread == g_engine_thread) {
        // like Ctrl+C: that also ends waiting functions and long calculations inside Python, and needs no lock
        g_signal_sent = true;
        PyErr_SetInterruptEx(SIGINT);
        pthread_kill(g_engine_pthread, SIGURG);
    }
    PythonGILState gil;
    // holding the lock: the plugin cannot come to its end now, so nobody else is hit
    if (gil && pk_must_stop(thread)) PyThreadState_SetAsyncExc((unsigned long) thread, g_stopped);
}

extern "C" void tell(const char *event) { Host::event("plugin_watch", json::parse(event, nullptr, false)); }

} // namespace

PluginPause::PluginPause() { watch_pause(); }
PluginPause::~PluginPause() { watch_resume(); }

bool plugin_holds_engine() { return g_on_engine > 0; }

void plugins_slice_begin()
{
    tl_slices = true;
    plugins_forget_errors();
}

bool plugin_took_part() { return !tl_last.empty(); }

void plugins_forget_errors()
{
    tl_last.clear();
    tl_failed.clear();
}
void plugins_cancel_slicing()
{
    try { pk("cancel_slicing"); } catch (const std::exception &) {}
}

// ---- Python

namespace {

// Runs once, before any plugin. _slicer is the module below.
constexpr char BOOT[] = R"PY(
import io, os, sys, threading, time
import _slicer

class PluginStopped(BaseException):
    """The person pressed stop, or the slicing was canceled."""

class _Out(io.TextIOBase):
    encoding, errors = "utf-8", "replace"
    def __init__(self, error):
        self._error = error
    def writable(self):
        return True
    def write(self, text):
        if not isinstance(text, str):
            raise TypeError(f"write() argument must be str, not {type(text).__name__}")
        cut = text if len(text) <= 20000 else text[:20000] + " ...\n"
        _slicer.write(self._error, cut.encode("utf-8", "replace"))
        return len(text)

sys.stdout, sys.stderr = _Out(False), _Out(True)
sys.pycache_prefix = _slicer.cache
os.environ["TMPDIR"] = _slicer.temp

# waiting happens in short pieces, so that stop reaches a plugin that sleeps or waits on any thread
_sleep, _now = time.sleep, time.monotonic
def sleep(seconds, /):
    if not isinstance(seconds, (int, float)) or not 0.2 < seconds < 1e9:
        return _sleep(seconds)
    end = _now() + seconds
    while (left := end - _now()) > 0:
        _sleep(min(left, 0.2))
sleep.__doc__ = _sleep.__doc__
time.sleep = sleep

_wait, _join = threading.Condition.wait, threading.Thread.join
def _cond_wait(self, timeout=None):
    end = None if timeout is None else _now() + timeout
    while True:
        # nobody can notify between two pieces: the lock is held then
        if _wait(self, 0.2 if end is None else max(min(end - _now(), 0.2), 0)):
            return True
        if end is not None and _now() >= end:
            return False
def _thread_join(self, timeout=None):
    end = None if timeout is None else _now() + timeout
    while True:
        _join(self, 0.2 if end is None else max(min(end - _now(), 0.2), 0))
        if not self.is_alive() or (end is not None and _now() >= end):
            return
threading.Condition.wait, threading.Thread.join = _cond_wait, _thread_join

# these would close the whole app
def _no(name):
    def closed(*_):
        raise RuntimeError(f"os.{name}() would close the whole app. Use return to stop early.")
    return closed
os._exit, os.abort = _no("_exit"), _no("abort")

# a thread belongs to the plugin that started it: the same rules, its own folder, its own output, and it ends with it
_threads = []
_start, _boot = threading.Thread.start, threading.Thread._bootstrap_inner
def _start_for(self):
    self._slicer_plugin = _slicer.current()
    if self._slicer_plugin:
        _threads[:] = [t for t in _threads if t.is_alive()]
        _threads.append(self)
    return _start(self)
def _boot_for(self):
    _slicer.adopt(getattr(self, "_slicer_plugin", ""))
    return _boot(self)
threading.Thread.start, threading.Thread._bootstrap_inner = _start_for, _boot_for

def end_threads(plugin):
    """After a plugin was turned off: its threads end at their next step."""
    left = [t for t in _threads if t._slicer_plugin == plugin and t.is_alive()]
    for t in left:
        _slicer.stop(t.ident)
    return len(left)

# a plugin that calls itself a million times leaves an error with a million lines
_limit = sys.setrecursionlimit
sys.setrecursionlimit = lambda limit: _limit(min(limit, 10000))

def check(text):
    """What Python itself says about a program text: (line, column, words) or None."""
    import warnings
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            compile(text, "plugin.py", "exec", dont_inherit=True)
        except SyntaxError as e:
            return (e.lineno or 1, e.offset or 1, str(e.msg))
        except (ValueError, MemoryError, RecursionError, OverflowError) as e:
            return (1, 1, str(e) or type(e).__name__)

def table():
    """Everything in the orca module, for the help and the checks (pluginkit, api.rs)."""
    import json, types, orca
    items, seen = [], set()
    def add(path, kind, thing, **more):
        items.append({"p": path, "k": kind, "d": getattr(thing, "__doc__", None) or "", **more})
    def value(x):
        try:
            return str(int(x))
        except Exception:
            return repr(x)[:80]
    def walk(path, thing):
        if isinstance(thing, types.ModuleType):
            if path in seen:
                return
            seen.add(path)
            add(path, "module", thing)
            for name in sorted(vars(thing)):
                if not name.startswith("_"):
                    walk(f"{path}.{name}", getattr(thing, name))
        elif isinstance(thing, type):
            bases = [names[b] for b in thing.__mro__[1:] if b in names]
            add(path, "class", None, d=(thing.__doc__ or "").split("\n\nMembers:")[0], b=bases, g=getattr(thing.__init__, "__doc__", None) or "")
            members = getattr(thing, "__members__", {}) if hasattr(thing, "__members__") else {}
            for name, m in members.items():
                add(f"{path}.{name}", "value", None, v=value(m))
            for name, m in sorted(vars(thing).items()):
                if name.startswith("_") or name in members or name in ("name", "value") and members:
                    continue
                if isinstance(m, property):
                    add(f"{path}.{name}", "property", m, g=getattr(m.fget, "__doc__", None) or "", w=m.fset is not None)
                elif callable(m) or isinstance(m, (staticmethod, classmethod)):
                    add(f"{path}.{name}", "method", getattr(thing, name))
        elif callable(thing):
            add(path, "function", thing)
        else:
            add(path, "value", None, d="", v=value(thing))
    names = {}
    def name_classes(path, thing):
        for name in sorted(vars(thing)):
            x = getattr(thing, name)
            if isinstance(x, types.ModuleType) and x.__name__.startswith("orca") and f"{path}.{name}" not in names.values() and len(path) < 60:
                name_classes(f"{path}.{name}", x)
            elif isinstance(x, type):
                names.setdefault(x, f"{path}.{name}")
    name_classes("orca", orca)
    walk("orca", orca)
    return json.dumps({"python": sys.version.split()[0], "items": items})
)PY";

fs::path     g_cache;            // sys.pycache_prefix: compiled texts, in the data folder (the resources are only read by plugins)
fs::path     g_temp;             // for tempfile
std::string  g_last_end;         // how the app ended the last time: "crash", "hang", "memory", "user", "update", "self" or ""
std::int64_t g_last_end_ms{0};   // and when

std::string running_plugin() { return tl_running.empty() ? tl_last : tl_running.back(); }

py::object *g_boot{nullptr};   // the names of BOOT; never freed, Python outlives everything here

} // namespace
} // namespace orca

PYBIND11_EMBEDDED_MODULE(_slicer, m)
{
    m.attr("cache") = orca::g_cache.string();
    m.attr("temp")  = orca::g_temp.string();
    m.def("write", [](bool error, py::bytes text) {
        char      *p = nullptr;
        Py_ssize_t n = 0;
        // the slicer writes an error of a plugin with the audit off: it still belongs to the plugin
        std::string plugin = PluginAuditManager::instance().current_plugin();
        if (plugin.empty()) plugin = orca::running_plugin();
        if (PyBytes_AsStringAndSize(text.ptr(), &p, &n) == 0) pk_print(plugin.c_str(), error, p, size_t(n));
    });
    m.def("current", [] { return PluginAuditManager::instance().current_plugin(); });
    m.def("stop", [](unsigned long thread) { return PyThreadState_SetAsyncExc(thread, orca::g_stopped); });
    m.def("adopt", [](const std::string &key) { PluginAuditManager::instance().set_current_plugin(key); });
}

namespace orca {

void plugins_before_python()
{
    g_engine_thread  = PyThread_get_thread_ident();
    g_engine_pthread = pthread_self();
    g_cache          = fs::path(data_dir()) / "python" / "cache";
    g_temp           = fs::path(data_dir()) / "python" / "tmp";
    boost::system::error_code ec;
    fs::remove_all(g_temp, ec);
    fs::create_directories(g_temp, ec);
    fs::create_directories(g_cache, ec);
    // a signal that does nothing, only to wake this thread from waiting in the system
    struct sigaction sa = {};
    sa.sa_handler       = [](int) {};
    sigaction(SIGURG, &sa, nullptr);

    pk_guard_start(interrupt, tell);
    PyMemAllocatorEx raw = {nullptr, pk_malloc, pk_calloc, pk_realloc, pk_mfree};
    PyMem_SetAllocator(PYMEM_DOMAIN_RAW, &raw);
    PyObjectArenaAllocator blocks = {nullptr, pk_block, pk_unblock};
    PyObject_SetArenaAllocator(&blocks);
    set_plugin_call_watch({watch_begin, watch_end, watch_pause, watch_resume});

    // turns off whoever had the word when the app ended the last time, before anything is loaded
    const json r = pk("init", {{"data", data_dir()}, {"why", g_last_end}, {"ended", g_last_end_ms}, {"log", (fs::path(data_dir()) / "log" / "plugins.log").string()}});
    for (const json &key : r["off"]) BOOST_LOG_TRIVIAL(warning) << "plugins: " << key << " was turned off";

    // before somebody else's plugin is turned on: who made it and what it can reach
    PluginManager::set_load_gate_fn([](const PluginDescriptor &d, std::string &why, bool &skip_deps) -> bool {
        // a change within one second and of the same length would run the old text from the cache
        boost::system::error_code ec;
        fs::remove_all(g_cache / fs::path(d.plugin_root).relative_path(), ec);
        try {
            json g    = pk("gate", {{"key", d.plugin_key}, {"path", d.entry_path}, {"needs", d.dependencies}, {"packages", PythonInterpreter::shared_packages_dir()}, {"error", d.error}});
            skip_deps = skip_deps || g.value("ready", false);
            if (g.value("allow", false)) return true;
            g["kind"] = "plugin_consent";
            if (!Host::ask(g).value("ok", false)) return false;
            pk("trust", {{"key", d.plugin_key}});
            return true;
        } catch (const std::exception &e) {
            why = e.what();
            return false;
        }
    });
}

void plugins_after_python()
{
    PythonGILState gil;
    if (!gil) return;
    try {
        py::dict names;
        names["__builtins__"] = py::module_::import("builtins");
        names["__name__"]     = "slicer_boot";
        py::exec(BOOT, names);
        g_boot    = new py::object(names);
        g_stopped = names["PluginStopped"].cast<py::object>().release().ptr();
        pk("api_set", json::parse(names["table"]().cast<std::string>()));
    } catch (const std::exception &e) {
        BOOST_LOG_TRIVIAL(error) << "plugins: " << e.what();
    }
}

void plugins_unloaded(const std::string &key)
{
    PythonGILState gil;
    if (!gil || !g_boot) return;
    try {
        if (const int n = g_boot->attr("__getitem__")("end_threads")(key).cast<int>()) BOOST_LOG_TRIVIAL(info) << "plugins: ending " << n << " threads of " << key;
    } catch (const std::exception &e) {
        BOOST_LOG_TRIVIAL(warning) << "plugins: " << e.what();
    }
}

json plugin_trouble(const std::string &what)
{
    // the plugin that raised it, or the last one on this thread if the slicer names a part of it (then the plugin gave
    // back an error itself)
    std::string key = tl_failed;
    std::string part;
    if (!key.empty() || !tl_last.empty())
        for (const auto &c : PluginManager::instance().get_plugin_capabilities(key.empty() ? tl_last : key, PluginCapabilityType::Unknown, false))
            if (c && c->name().size() > part.size() && what.find(c->name()) != std::string::npos) part = c->name();
    if (key.empty() && !part.empty()) key = tl_last;
    PluginDescriptor d;
    if (key.empty() || !PluginManager::instance().try_get_plugin_descriptor(key, d)) return nullptr;
    // the slicer's own words come first, up to a ": " behind the name of the part
    const size_t at = what.find(": ", part.empty() ? 0 : what.find(part) + part.size());
    json t = pk("explain", {{"text", at == std::string::npos ? what.substr(0, 8000) : what.substr(at + 2, 8000)}, {"file", d.entry_path}, {"name", d.name}});
    t["plugin"] = d.plugin_key;
    t["name"]   = d.name;
    t["detail"] = what.substr(0, 8000);
    return t;
}

std::string plugin_error_text(const std::string &what)
{
    const json t = plugin_trouble(what);
    return t.is_null() ? what : t["sentence"].get<std::string>();
}

// ---- the scripts of the settings

static std::set<std::string> g_without;   // texts for which somebody said "without" since the start
static std::mutex            g_without_mutex;
static thread_local bool     tl_script_failed = false;

static std::string scripts_of(const DynamicPrintConfig &config)
{
    std::string text;
    if (const auto *o = config.option<ConfigOptionStrings>("post_process"))
        for (const std::string &s : o->values)
            if (const std::string t = boost::trim_copy(s); !t.empty()) text += (text.empty() ? "" : "\n") + t;
    return text;
}

static bool without_scripts(const std::string &text)
{
    std::lock_guard<std::mutex> l(g_without_mutex);
    return g_without.count(text) > 0;
}

void ask_about_scripts(const DynamicPrintConfig &config)
{
    const std::string text = scripts_of(config);
    if (text.empty() || without_scripts(text) || pk("script_trusted", {{"text", text}}) == true) return;
    const std::string answer = Host::ask({{"kind", "script_consent"}, {"text", text}}).value("answer", std::string());
    if (answer == "run") pk("script_trust", {{"text", text}, {"yes", true}});
    else if (answer == "without") {
        std::lock_guard<std::mutex> l(g_without_mutex);
        g_without.insert(text);
    } else
        throw CommandError("Canceled.");
}

} // namespace orca
namespace Slic3r { namespace {
// for the copied run_post_process_scripts: 0, or an error that says it in plain words
int run_script_here(const std::string &script, const std::string &file, const DynamicPrintConfig &config)
{
    nlohmann::json env = nlohmann::json::object();
    for (const std::string &key : config.keys()) env["SLIC3R_" + boost::to_upper_copy(key)] = config.opt_serialize(key);
    env["SLIC3R_PP_HOST"]        = orca::tl_host;
    env["SLIC3R_PP_OUTPUT_NAME"] = orca::tl_output_name;
    try {
        orca::pk("script_run", {{"command", script}, {"file", file}, {"env", env}, {"lane", orca::lane_of("script")}, {"thread", PyThread_get_thread_ident()}});
    } catch (...) {
        orca::tl_script_failed = true;
        throw;
    }
    return 0;
}
#include "slic3r/GUI/PostProcess.inc"
}} // namespace Slic3r
namespace orca {

std::string plugins_finish_gcode(const std::string &gcode, bool in_place, const std::string &host, std::string &name, const DynamicPrintConfig &config)
{
    DynamicPrintConfig c    = config;
    const std::string  text = scripts_of(c);
    if (!text.empty() && (without_scripts(text) || pk("script_trusted", {{"text", text}}) != true)) {
        c.option<ConfigOptionStrings>("post_process")->values.clear();
        // sliced without a press on the button (Auto slice): nobody could be asked
        if (!without_scripts(text)) Host::event("toast", {{"text", "The post-processing script of these settings was not run. Slice again to be asked about it."}});
    }
    std::string path = gcode;
    tl_host          = host;
    tl_output_name   = name;
    tl_script_failed = false;
    try {
        return run_post_process_scripts(path, !in_place, host, name, c) ? path : std::string();
    } catch (...) {
        if (tl_script_failed) pk("script_trust", {{"text", text}, {"yes", false}});   // asked again next time: it can also go without
        throw;
    }
}

void finish_copy(const PlateSlice &ps, const std::string &file, const std::string &host, std::string &name)
{
    if (!ps.print || ps.print->is_BBL_printer() || Plater::get().opened_file()) return;
    const DynamicPrintConfig config = ps.print->full_print_config();
    ask_about_scripts(config);
    plugins_forget_errors();
    try {
        plugins_finish_gcode(file, true, host, name, config);
    } catch (const std::exception &ex) {
        throw CommandError(plugin_error_text(ex.what()));
    }
}

// ---- the commands that need Python or the slicer

namespace {

PluginManager &manager() { return PluginManager::instance(); }

json explained(const std::string &key, std::string error)
{
    if (error.empty()) return nullptr;
    if (error.size() > 8000) error = error.substr(0, 8000) + "...";
    PluginDescriptor d;
    manager().try_get_plugin_descriptor(key, d);
    json t      = pk("explain", {{"text", error}, {"file", d.entry_path}, {"name", d.name}});
    t["detail"] = error;
    return t;
}

constexpr char SLICING_OPTION[] = "slicing_pipeline_plugin";   // of the process settings: names of parts

std::vector<std::string> used_parts()
{
    const auto *o = Core::get().preset_bundle->prints.get_edited_preset().config.option<ConfigOptionStrings>(SLICING_OPTION);
    std::vector<std::string> v = o ? o->values : std::vector<std::string>{};
    v.erase(std::remove(v.begin(), v.end(), std::string()), v.end());
    return v;
}

void use_parts(const std::vector<std::string> &v)
{
    if (v == used_parts()) return;
    Core::get().call("config.set", {{"type", "print"}, {"key", SLICING_OPTION}, {"value", v}});
    Host::event("presets", Core::get().call("presets.state", json::object()));
}

std::vector<std::string> slicing_parts(const std::string &key)
{
    std::vector<std::string> v;
    for (const auto &c : manager().get_plugin_capabilities(key, PluginCapabilityType::SlicingPipeline, false))
        if (c) v.push_back(c->name());
    return v;
}

// one row of the list: what Rust read from the file, and how the plugin is right now
json live(json row)
{
    const std::string key = row["key"];
    PluginDescriptor  d;
    const bool        known = manager().try_get_plugin_descriptor(key, d);
    const auto        used  = used_parts();
    json              parts = json::array();
    for (const auto &c : manager().get_plugin_capabilities(key, PluginCapabilityType::Unknown, false)) {
        if (!c) continue;
        json p = {{"name", c->name()}, {"kind", plugin_capability_type_to_string(c->type())}, {"on", c->is_enabled()}, {"own_settings", c->config_ui_available()}};
        if (c->type() == PluginCapabilityType::SlicingPipeline) p["used"] = std::find(used.begin(), used.end(), c->name()) != used.end();
        if (c->type() == PluginCapabilityType::Pages) p["page"] = "plugin." + key + "." + c->name();
        const json config = capability_get_config(*c);
        p["settings"]     = config.is_object() && !config.empty();
        parts.push_back(std::move(p));
    }
    row["parts"]   = parts;
    row["on"]      = manager().is_plugin_loaded(key);
    row["loading"] = manager().is_plugin_load_in_progress(key);
    row["trouble"] = known ? explained(key, d.normalized_error()) : json(nullptr);
    row["cloud"]   = known && d.is_cloud_plugin();
    if (PluginInstallState s; manager().get_install_state(key, s)) {
        const PluginPermissions &p = s.permissions;
        row["allowed"] = {{"fs_read", p.fs_read}, {"fs_readwrite", p.fs_readwrite}, {"network_http", p.network_http}, {"network_socket", p.network_socket}, {"process", p.process},
                          {"events", p.events}, {"threading", p.threading}, {"full_access", p.full_access}};
    }
    return row;
}

json row_of(const std::string &key)
{
    for (const json &r : pk("shelf"))
        if (r["key"] == key) return live(r);
    throw CommandError("This plugin is not there any more.");
}

json turn(const std::string &key, bool on)
{
    if (!on) {
        pk("stop_plugin", {{"key", key}});
        manager().unload_plugin(key);
        manager().clear_plugin_error(key);
        return row_of(key);
    }
    manager().load_plugin(key);   // asks (the gate above), then works on a thread of its own: "loading" until the event "plugins"
    return row_of(key);
}

// installs a file whose name is safe already and finds it
std::string install(const std::string &path, bool own)
{
    PluginDescriptor   d;
    std::string        error;
    const std::string  key = make_local_plugin_key(fs::path(path).stem().string());
    PluginInstallState before;
    const bool         had = own && manager().get_install_state(key, before);
    pk("stop_plugin", {{"key", key}});
    if (!manager().install_plugin(path, d, error)) throw CommandError(error.empty() ? "The plugin could not be installed." : error);
    manager().rescan_plugins();
    // your own plugin keeps what you allowed it; from others every new file has to ask again
    if (PluginInstallState now; had && manager().get_install_state(key, now)) {
        now.permissions = before.permissions;
        manager().try_get_plugin_descriptor(key, d);
        write_install_state(fs::path(d.plugin_root), now);
    }
    return key;
}

// what is saved now becomes the installed plugin, freshly loaded
json install_own(const std::string &id)
{
    const json f          = pk("install_file", {{"id", id}});
    const std::string key = install(f["path"], true);
    pk("trust", {{"key", key}, {"own", true}});
    return turn(key, true);
}

// ---- running a script, and taking back what it did to the presets

struct Before
{
    std::string                name[3];
    DynamicPrintConfig         config[3];
    std::map<std::string, int> changed;   // setting -> which of the three
} g_before;

PresetCollection &presets(int i) { PresetBundle &b = *Core::get().preset_bundle; return i == 0 ? static_cast<PresetCollection &>(b.prints) : i == 1 ? b.filaments : b.printers; }

json run(const std::string &key, const std::string &part)
{
    std::shared_ptr<PluginCapabilityInterface> cap;
    for (const auto &c : manager().get_plugin_capabilities(key, PluginCapabilityType::Script))
        if (c && !cap && (part.empty() || part == c->name())) cap = c;
    if (!cap) throw CommandError("This plugin has nothing to start.");
    g_before = Before{};
    for (int i = 0; i < 3; ++i) {
        g_before.name[i]   = presets(i).get_selected_preset_name();
        g_before.config[i] = presets(i).get_edited_preset().config;
    }
    const auto ended = [key, name = cap->name()](const ScriptCompletion &r) {
        manager().clear_plugin_error(key);   // the list keeps it only when the plugin cannot be used at all
        const bool bad     = !r.error.empty() || r.result.status == PluginResult::FatalError || r.result.status == PluginResult::RecoverableError;
        json       changed = json::array();
        for (int i = 0; i < 3; ++i) {
            const DynamicPrintConfig &now = presets(i).get_edited_preset().config;
            if (g_before.name[i] != presets(i).get_selected_preset_name()) {
                changed.push_back({{"key", ""}, {"old", g_before.name[i]}, {"new", presets(i).get_selected_preset_name()}});
                continue;   // another preset is chosen now: its values say nothing about the one of before
            }
            for (const std::string &k : now.diff(g_before.config[i])) {
                g_before.changed[k]         = i;
                const ConfigOptionDef *def = print_config_def.get(k);
                changed.push_back({{"key", k}, {"name", def ? def->label : k}, {"old", g_before.config[i].opt_serialize(k)}, {"new", now.opt_serialize(k)}});
            }
        }
        Host::event("plugin_ran", {{"key", key}, {"part", name}, {"text", r.result.message}, {"data", r.result.data}, {"changed", changed}, {"trouble", explained(key, r.error)},
                                   {"state", r.cancelled ? "canceled" : bad ? "error" : r.result.status == PluginResult::Skipped ? "skipped" : "done"}});
        if (!changed.empty()) Host::event("presets", Core::get().call("presets.state", json::object()));
    };
    const auto l = manager().launch_script_capability(key, cap->name(), ended);
    if (!l.launched_async) ended(l.outcome);
    return true;
}

json run_undo()
{
    for (const auto &[k, i] : g_before.changed) presets(i).get_edited_preset().config.set_key_value(k, g_before.config[i].option(k)->clone());
    for (int i = 0; i < 3; ++i) presets(i).update_dirty();
    g_before.changed.clear();
    Core::get().invalidate_full_config();
    presets_changed();
    Host::event("presets", Core::get().call("presets.state", json::object()));
    return true;
}

// ---- trying a slicing plugin on the plate, and taking it back

struct Try
{
    bool                     active{false};
    std::string              key;
    int                      plate{0};
    std::vector<std::string> before;   // the parts in use
    bool                     was_sliced{false};
    json                     numbers;  // of the slicing before
} g_try;

std::vector<std::string> without(std::vector<std::string> v, const std::vector<std::string> &parts)
{
    v.erase(std::remove_if(v.begin(), v.end(), [&](const std::string &p) { return std::find(parts.begin(), parts.end(), p) != parts.end(); }), v.end());
    return v;
}

json numbers_of(int plate)
{
    PlateSlice *ps = Slicer::get().slice(plate);
    if (!ps || !ps->print) return nullptr;
    const PrintStatistics &st = ps->print->print_statistics();
    size_t layers = 0;
    for (const PrintObject *o : ps->print->objects()) layers = std::max(layers, o->layers().size());
    return {{"time", ps->result.print_statistics.modes[0].time}, {"weight", st.total_weight}, {"filament_m", st.total_used_filament / 1000.}, {"layers", layers}};
}

bool sliced(int plate) { const PlateSlice *ps = Slicer::get().current(plate); return ps && fs::exists(ps->gcode_path); }

// slices the plate with this plugin, whatever the settings say; the numbers of before are kept for the comparison
json try_start(const std::string &key)
{
    if (Slicer::get().running()) throw CommandError("The slicer is still working. Wait until it is done, or cancel it.");
    const auto parts = slicing_parts(key);
    if (parts.empty()) throw CommandError("This plugin has no part that works on a slicing.");
    const int plate = Plater::get().current_plate;
    if (Plater::get().plates[plate].instances.empty()) throw CommandError("There is nothing on the plate. Put a model on it first.");
    if (!g_try.active) g_try = {true, key, plate, without(used_parts(), parts), sliced(plate), sliced(plate) ? numbers_of(plate) : json(nullptr)};
    g_try.key   = key;
    g_try.plate = plate;
    std::vector<std::string> all = g_try.before;
    all.insert(all.end(), parts.begin(), parts.end());
    use_parts(all);
    {
        // the settings may be the same as before (a second try): the new program text has to run anyway
        PlateSlice                 *ps = Slicer::get().slice(plate);
        std::lock_guard<std::mutex> l(Slicer::get().result_mutex);
        if (ps->print) ps->print->clear();
        ps->valid = Plater::get().plates[plate].slice_valid = false;
    }
    Core::get().call("project.backup_now", json::object());
    return {{"slicing", Core::get().call("slice.start", {{"plate", plate}}) == true}, {"plate", plate}};
}

// what came out: numbers before and after, and what the plugin did to the print file itself
json try_result()
{
    if (!g_try.active) throw CommandError("Nothing is being tried.");
    if (!sliced(g_try.plate)) throw CommandError("The plate is not sliced.");
    PlateSlice *ps = Slicer::get().slice(g_try.plate);
    json r = {{"before", g_try.numbers}, {"after", numbers_of(g_try.plate)}, {"file", nullptr}};
    // without the plugin's last step the preview's file is already the right one to compare with
    std::string name = "print.gcode";
    try {
        DynamicPrintConfig config = ps->print->full_print_config();
        if (auto *o = config.option<ConfigOptionStrings>("post_process")) o->values.clear();   // only what the plugin does
        plugins_forget_errors();
        const std::string done = plugins_finish_gcode(ps->gcode_path, false, "File", name, config);
        if (!done.empty()) {
            r["file"] = pk("diff", {{"old", ps->gcode_path}, {"new", done}});
            boost::system::error_code ec;
            fs::remove(done, ec);
        }
    } catch (const CommandError &) {
        throw;
    } catch (const std::exception &e) {
        r["trouble"] = plugin_trouble(e.what());
    }
    return r;
}

json try_undo()
{
    if (!g_try.active) return false;
    const Try t = g_try;
    g_try       = Try{};
    use_parts(t.before);
    if (t.was_sliced && !Slicer::get().running()) Core::get().call("slice.start", {{"plate", t.plate}});
    return true;
}

Commands reg({
    // what the system says about the end of the last run; given before the plugins start
    {"maker.last_end", [](const json &a) -> json {
         g_last_end    = a.value("why", std::string());
         g_last_end_ms = a.value("ms", std::int64_t(0));
         return nullptr;
     }},
    // all installed plugins and how they are
    {"maker.installed", [](const json &) -> json {
         json out = json::array();
         for (const json &r : pk("shelf")) out.push_back(live(r));
         return {{"plugins", out}, {"python", PythonInterpreter::instance().is_initialized()}, {"trouble", PythonInterpreter::instance().last_error()}, {"trying", g_try.active ? json(g_try.key) : json(nullptr)}};
     }},
    {"maker.row", [](const json &a) -> json { return row_of(str_arg(a, "key")); }},
    {"maker.turn", [](const json &a) -> json { return turn(str_arg(a, "key"), a.value("on", true)); }},
    {"maker.install_own", [](const json &a) -> json { return install_own(str_arg(a, "id")); }},
    // a file from somebody else: looked through first, then asked, then installed and turned on
    {"maker.install", [](const json &a) -> json {
         const std::string path = str_arg(a, "path"), name = a.value("name", std::string());
         json info    = pk("inspect", {{"path", path}, {"name", name}});
         info["kind"] = "plugin_consent";
         info["new"]  = true;
         PluginDescriptor d;
         info["replaces"] = manager().try_get_plugin_descriptor(info["key"], d) ? json(d.version.empty() ? d.name : d.version) : json(nullptr);
         if (!Host::ask(info).value("ok", false)) return nullptr;
         const json f          = pk("prepare", {{"path", path}, {"name", name}, {"folder", (fs::path(temporary_dir()) / "plugin").string()}});
         const std::string key = install(f["path"], false);
         pk("trust", {{"key", key}});
         boost::system::error_code ec;
         fs::remove(f["path"].get<std::string>(), ec);
         return turn(key, true);
     }},
    {"maker.remove", [](const json &a) -> json {
         const std::string key = str_arg(a, "key");
         auto parts            = slicing_parts(key);
         pk("stop_plugin", {{"key", key}});
         PluginDescriptor d;
         manager().try_get_plugin_descriptor(key, d);
         std::string error;
         if (!manager().delete_plugin(key, error)) throw CommandError(error);
         boost::system::error_code ec;
         if (!d.plugin_root.empty()) fs::remove_all(g_cache / fs::path(d.plugin_root).relative_path(), ec);   // its compiled texts
         use_parts(without(used_parts(), parts));
         if (g_try.key == key) g_try = Try{};
         return true;
     }},
    // use a slicing plugin with the current process settings, or not
    {"maker.use", [](const json &a) -> json {
         const std::string key = str_arg(a, "key");
         const auto parts = slicing_parts(key);
         auto       used  = without(used_parts(), parts);
         if (a.value("on", true)) used.insert(used.end(), parts.begin(), parts.end());
         use_parts(used);
         if (g_try.key == key) g_try = Try{};   // it stays now
         return row_of(key);
     }},
    // presses the button of a script plugin. It works on a thread of its own; how it ended comes as the event "plugin_ran",
    // what it prints is in maker.output
    {"maker.run", [](const json &a) -> json { return run(str_arg(a, "key"), a.value("part", std::string())); }},
    {"maker.run_undo", [](const json &) -> json { return run_undo(); }},
    // what somebody allowed it (upstream's permissions): takes entries back, or turns the two switches
    {"maker.allow", [](const json &a) -> json {
         PluginPermissionMutation m;
         static const std::map<std::string, PluginPermissionCategory> kinds = {{"fs_read", PluginPermissionCategory::FsRead}, {"fs_readwrite", PluginPermissionCategory::FsReadWrite}, {"network_http", PluginPermissionCategory::NetworkHttp},
             {"network_socket", PluginPermissionCategory::NetworkSocket}, {"process", PluginPermissionCategory::Process}, {"events", PluginPermissionCategory::Events}};
         if (auto k = kinds.find(a.value("kind", std::string())); k != kinds.end()) m.remove.push_back({k->second, str_arg(a, "value")});
         if (a.contains("threading")) m.threading = a["threading"].get<bool>();
         if (a.contains("full_access")) m.full_access = a["full_access"].get<bool>();
         if (!manager().mutate_plugin_permissions(str_arg(a, "key"), m)) throw CommandError("This could not be changed.");
         return row_of(str_arg(a, "key"));
     }},
    {"maker.try_start", [](const json &a) -> json { return try_start(str_arg(a, "key")); }},
    {"maker.try_result", [](const json &) -> json { return try_result(); }},
    {"maker.try_undo", [](const json &) -> json { return try_undo(); }},
    // the pictures a texture plugin offers
    {"maker.textures", [](const json &a) -> json {
         json out = json::array();
         PluginDescriptor d;
         manager().try_get_plugin_descriptor(str_arg(a, "key"), d);
         for (const auto &c : manager().get_plugin_capabilities(d.plugin_key, PluginCapabilityType::ResourceTexture))
             if (auto t = std::dynamic_pointer_cast<ResourceTexturePluginCapability>(c)) {
                 std::string error;
                 for (const std::string &f : collect_resource_texture_files(t->texture_dir(), d.plugin_root, error)) out.push_back({{"name", fs::path(f).stem().string()}, {"path", f}});
             }
         return out;
     }},
    // what a printer plugin says about itself
    {"maker.printer", [](const json &a) -> json {
         json out = json::array();
         for (const auto &c : manager().get_plugin_capabilities(str_arg(a, "key"), PluginCapabilityType::PrinterConnection))
             if (auto p = std::dynamic_pointer_cast<PrinterAgentPluginCapability>(c)) {
                 try {
                     const AgentInfo i = p->get_agent_info();
                     out.push_back({{"id", i.id}, {"name", i.name}, {"version", i.version}, {"text", i.description}});
                 } catch (const std::exception &e) {
                     out.push_back({{"trouble", explained(c->audit_plugin_key(), e.what())}});
                 }
             }
         return out;
     }},
    // the settings a plugin keeps (PluginConfig), as JSON
    {"maker.settings", [](const json &a) -> json {
         const PluginCapabilityId id{plugin_capability_type_from_string(str_arg(a, "kind")), str_arg(a, "part"), str_arg(a, "key")};
         auto c = manager().get_plugin_capability(id, false);
         if (!c) throw CommandError("This plugin is off.");
         if (a.contains("values") && !capability_save_config(*c, a["values"])) throw CommandError("The settings could not be saved.");
         if (a.value("reset", false)) capability_save_config(*c, c->get_default_config());
         json defaults = json::object();
         try { defaults = c->get_default_config(); } catch (const std::exception &) {}
         return {{"values", capability_get_config(*c)}, {"defaults", defaults}};
     }},
});

// on the caller's thread, also while a plugin holds the engine
PureCommands pure({
    // the check of pluginkit, with the mistake Python itself sees
    {"maker.check", [](const json &a) -> json {
         json b = a;
         // not while a plugin runs: it can hold Python's lock for long, and somebody waits for this answer
         if (g_boot && a.value("python", true) && pk("running").empty()) {
             PythonGILState gil;
             if (gil) {
                 try {
                     py::object r = g_boot->attr("__getitem__")("check")(a.at("text").get<std::string>());
                     b.erase("python");
                     if (!r.is_none()) {
                         const py::tuple t = r;
                         b["python"]       = {{"line", t[0].cast<int>()}, {"col", t[1].cast<int>()}, {"message", t[2].cast<std::string>()}};
                     }
                 } catch (const std::exception &e) {
                     BOOST_LOG_TRIVIAL(warning) << "maker.check: " << e.what();
                 }
             }
         }
         return pk("check", b);
     }},
    // for the tests: the table as Python gives it
    {"maker.table", [](const json &) -> json {
         PythonGILState gil;
         if (!gil || !g_boot) throw CommandError("Python is not running");
         return json::parse(g_boot->attr("__getitem__")("table")().cast<std::string>());
     }},
});

} // namespace
} // namespace orca
