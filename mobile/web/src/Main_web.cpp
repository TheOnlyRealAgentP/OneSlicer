// The engine as a web page's module: takes the same JSON commands as the Android app (../core/src/Jni.cpp) and answers with events.
// With threads the commands run one after the other on an engine thread, so the worker that loaded the module stays free: the browser
// starts threads and serves files only from there. Without threads they run at once.
// The same file is a command line program on a computer: engine SCRIPT, one "command {arguments}" per line.
#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstring>
#include <deque>
#include <fstream>
#include <iostream>
#include <mutex>
#include <thread>

#include <boost/log/trivial.hpp>

#include "CadView.hpp"
#include "Core.hpp"
#include "FitPrinter.hpp"
#include "Gizmos.hpp"
#include "Host.hpp"
#include "Host_web.hpp"
#include "LayersEditing.hpp"
#include "Preview.hpp"
#include "Slicer.hpp"
#include "Viewport.hpp"
#include "libslic3r/Utils.hpp"

#ifdef __EMSCRIPTEN__
#include <emscripten.h>
#include <emscripten/heap.h>
#include <pthread.h>
#endif

using orca::json;

static json run(const std::string &cmd, const std::string &args)
{
    const auto t0 = std::chrono::steady_clock::now();
    json out;
    try {
        json a = json::parse(args, nullptr, false);
        if (a.is_discarded()) a = json::object();
        if (cmd == "init") {
            if (a.value("presets_with_printer", false)) orca::presets_with_printer();
            out = {{"ok", orca::Core::get().init(a.value("resources", "/res"), a.value("data", "/data"), a.value("language", "en"))}};
        } else {
#ifndef __EMSCRIPTEN_PTHREADS__
            if (cmd.rfind("host.", 0) != 0) orca::web_command_begins();
#endif
            out = {{"ok", orca::Core::get().call(cmd, a)}};
        }
    } catch (const std::exception &ex) {
        out = {{"error", ex.what()}};
    } catch (...) {
        out = {{"error", "unknown error"}};
    }
    out["ms"] = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - t0).count();
    return out;
}

#ifdef __EMSCRIPTEN__

static int g_threads = 1;
extern "C" int __wrap_emscripten_num_logical_cores(void) { return g_threads; }   // what TBB takes as the number of processors

static void answer(int id, const std::string &cmd, json out)
{
    out["id"] = id;
    out["cmd"] = cmd;
    orca::web_emit("result", out.dump(-1, ' ', false, json::error_handler_t::replace));
}

#ifdef __EMSCRIPTEN_PTHREADS__
struct Job { int id; std::string cmd, args; };
// the commands of the engine, one after the other; and beside them the questions to the design tool, which answers while the slicer works
struct Line
{
    std::mutex              mutex;
    std::condition_variable cv;
    std::deque<Job>         jobs;
    void put(Job j) { { std::lock_guard<std::mutex> l(mutex); jobs.push_back(std::move(j)); } cv.notify_one(); }
};
static Line g_engine, g_design;

static void *work(void *line)
{
    Line &w = *static_cast<Line *>(line);
    for (;;) {
        Job j;
        {
            std::unique_lock<std::mutex> l(w.mutex);
            w.cv.wait(l, [&] { return !w.jobs.empty(); });
            j = std::move(w.jobs.front());
            w.jobs.pop_front();
        }
        answer(j.id, j.cmd, run(j.cmd, j.args));
    }
}
static void begin(Line &line)
{
    pthread_attr_t a;
    pthread_attr_init(&a);
    pthread_attr_setstacksize(&a, 16 << 20);
    pthread_t t;
    pthread_create(&t, &a, work, &line);
    pthread_detach(t);
}
static bool for_design(const char *cmd) { return !strcmp(cmd, "cad.call") || !strcmp(cmd, "cad.view") || !strcmp(cmd, "mixed.blend") || !strcmp(cmd, "mixed.curve"); }   // these are pure commands (CadView.cpp, Filaments.cpp): the colors of a recipe are asked for while its question waits
#endif

extern "C" {
EMSCRIPTEN_KEEPALIVE void web_start(int threads)
{
#ifdef __EMSCRIPTEN_PTHREADS__
    g_threads = threads < 1 ? 1 : threads;
    begin(g_engine);
#endif
}
EMSCRIPTEN_KEEPALIVE void web_post(int id, const char *cmd, const char *args)
{
#ifdef __EMSCRIPTEN_PTHREADS__
    static bool designs = false;
    if (!strcmp(cmd, "make.hurry")) return answer(id, cmd, run(cmd, args));   // it stops what the design tool's line works on, so it can't wait in it
    if (for_design(cmd)) {
        if (!designs) { designs = true; begin(g_design); }   // most visits never design
        return g_design.put({id, cmd, args});
    }
    g_engine.put({id, cmd, args});
#else
    answer(id, cmd, run(cmd, args));
#endif
}
// The command that the event "progress" named under "cancel": it can't wait in the line, because it stops what the line works on. Such a command has
// to be one of PureCommands and only sets a flag. Without threads this is never reached while something runs, see Host::event in Host_web.cpp.
EMSCRIPTEN_KEEPALIVE void web_cancel(const char *cmd) { run(cmd, "{}"); }
EMSCRIPTEN_KEEPALIVE void web_reply(const char *a) { orca::web_answer(a); }
// the app's 3D view and print preview, drawn by the worker that loaded the module into the page's canvas (its WebGL 2 context is current)
EMSCRIPTEN_KEEPALIVE void web_view_start() { orca::Viewport::get().gl_created(); }
EMSCRIPTEN_KEEPALIVE void web_view_resize(int w, int h) { orca::Viewport::get().resize(w, h); }
EMSCRIPTEN_KEEPALIVE int web_view_draw() { return orca::Viewport::get().draw(); }
// Where the picture is seen from, so that the page can put sizes and handles over it: 16 numbers that take a place to the picture (column by
// column), the eye, and the size of the picture in points
EMSCRIPTEN_KEEPALIVE void web_view_camera(double *out)
{
    const orca::Camera    cam = orca::Viewport::get().camera();
    const Eigen::Matrix4d m   = cam.projection(1, 10000) * cam.view();
    std::copy(m.data(), m.data() + 16, out);
    const Slic3r::Vec3d eye = cam.eye();
    for (int i = 0; i < 3; ++i) out[16 + i] = eye[i];
    out[19] = cam.width;
    out[20] = cam.height;
}
EMSCRIPTEN_KEEPALIVE void web_view_do(const char *text)
{
    static bool s_on_bar = false;
    const json a = json::parse(text, nullptr, false);
    if (!a.is_object()) return;
    auto &v = orca::Viewport::get();
    const std::string what = a.value("do", "");
    const double x = a.value("x", 0.), y = a.value("y", 0.);
    if (what == "orbit") v.orbit(x, y);
    else if (what == "pan") v.pan(x, y);
    else if (what == "zoom") v.zoom(a.value("factor", 1.), x, y);
    // a finger or the mouse button is down on the view or on a slider of the preview
    else if (what == "hold") { orca::Preview::get().pace().hold(a.value("on", false)); orca::cad_view::pace().hold(a.value("on", false)); }
    else if (what == "view") v.set_view(a.value("name", "iso"));
    else if (what == "zoom_to") v.zoom_to(a.value("name", "plate"));
    else if (what == "preview") { v.set_preview(a.value("on", false)); if (a.value("on", false)) orca::Preview::get().show_plate(a.value("plate", 0)); }
    else if (what == "preview_set") orca::Preview::get().set(a["set"]);
    // the bar of the layer heights at the right edge is held by a finger like a handle of any other tool
    else if (what == "drag_start") { s_on_bar = orca::LayersEditing::get().press(x, y); orca::web_emit("drag", json(s_on_bar || v.drag_start(x, y)).dump()); }
    else if (what == "drag_move") { if (s_on_bar) orca::LayersEditing::get().move(x, y); else v.drag_move(x, y); }
    else if (what == "drag_end") {
        if (s_on_bar) { orca::LayersEditing::get().release(); orca::web_emit("drag_end", R"({"gizmo": "layers"})"); }
        else orca::web_emit("drag_end", v.drag_end().dump());
        s_on_bar = false;
    }
    else if (what == "pick") orca::web_emit("pick", v.pick(x, y).dump());
    // the part of the picture that nothing of the page covers: what one looks at is in the middle of it
    else if (what == "free") v.set_free(x, y, a.value("r", 0.), a.value("b", 0.));
    // how many points of the picture one of the page's takes: how near a finger has to come depends on it, and how thick lines are
    else if (what == "design") orca::Gizmos::get().set_ui_scale(a.value("on", false) ? a.value("scale", 1.f) : 1.f);
}
EMSCRIPTEN_KEEPALIVE double web_heap() { return double(emscripten_get_heap_size()); }
}

int main() { return 0; }

#else   // a command line program

static std::mutex              g_done_mutex;
static std::condition_variable g_done_cv;
static bool                    g_done{false};
static json                    g_last;

int main(int argc, char **argv)
{
    if (argc < 2) { std::cerr << "usage: engine SCRIPT\n"; return 2; }
    orca::web_on_event = [](const std::string &kind, const std::string &data) {
        if (kind == "slice") {
            json e = json::parse(data, nullptr, false);
            if (e.value("state", "") != "progress") { std::cout << "event slice " << data << std::endl; std::lock_guard<std::mutex> l(g_done_mutex); g_last = e; }
        } else if (kind == "slice_finished") {
            { std::lock_guard<std::mutex> l(g_done_mutex); g_done = true; }
            g_done_cv.notify_all();
        } else if (kind == "not_asked")
            std::cout << "event " << kind << " " << data << std::endl;
    };
    std::ifstream in(argv[1]);
    int bad = 0;
    for (std::string line; std::getline(in, line);) {
        if (line.empty() || line[0] == '#') continue;
        const size_t sp = line.find(' ');
        const std::string cmd = line.substr(0, sp), args = sp == std::string::npos ? "{}" : line.substr(sp + 1);
        g_done = false;
        const auto t0 = std::chrono::steady_clock::now();
        json r = run(cmd, args);
        if (cmd == "slice.start" && r.contains("ok")) {
            std::unique_lock<std::mutex> l(g_done_mutex);
            g_done_cv.wait(l, [] { return g_done; });
            r["ms"] = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - t0).count();
            r["slice"] = g_last;
        }
        if (r.contains("error")) ++bad;
        std::string text = r.dump(-1, ' ', false, json::error_handler_t::replace);
        if (text.size() > 1500 && !getenv("FULL")) text = text.substr(0, 1500) + "...";
        std::cout << cmd << " " << r["ms"] << " ms " << text << std::endl;
    }
    std::cout.flush();
    _exit(bad ? 1 : 0);   // the engine's own threads never end
}
#endif
