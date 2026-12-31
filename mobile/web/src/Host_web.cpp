// The page's side of the engine: what Host.cpp does on Android with Java callbacks. Events go to the page as messages; a question
// waits for the page's answer when the engine has its own thread, else the harmless answer is taken.
#include <deque>
#include <condition_variable>
#include <mutex>

#ifdef __EMSCRIPTEN__
#include <emscripten.h>
#include <emscripten/threading.h>
#endif

#include "Core.hpp"
#include "Host.hpp"
#include "Host_web.hpp"
#include "Plater.hpp"
#ifdef __EMSCRIPTEN__
#include "EGL/egl.h"

EM_JS_DEPS(web_offscreen, "$GL");
EM_JS(int, web_offscreen_js, (), {
  if (typeof OffscreenCanvas === 'undefined') return 0;
  return GL.createContext(new OffscreenCanvas(1, 1), { alpha: true, depth: true, stencil: false, antialias: false, premultipliedAlpha: true,
    preserveDrawingBuffer: false, failIfMajorPerformanceCaveat: false, majorVersion: 2, minorVersion: 0, enableExtensionsByDefault: true });
});
EGLContext web_offscreen_context() { return web_offscreen_js(); }
#endif
#include "slic3r/GUI/I18N.hpp"
#include "slic3r/GUI/MsgDialog.hpp"

namespace orca {

static std::mutex              g_mutex;
static std::condition_variable g_cv;
static std::string             g_answer;
static bool                    g_answered{false};

void web_emit(const std::string &kind, const std::string &data)
{
#ifdef __EMSCRIPTEN_PTHREADS__
    MAIN_THREAD_ASYNC_EM_ASM({ const k = UTF8ToString($0); const d = UTF8ToString($1); _free($0); _free($1); Module.onEvent(k, d); }, strdup(kind.c_str()), strdup(data.c_str()));
#elif defined(__EMSCRIPTEN__)
    EM_ASM({ Module.onEvent(UTF8ToString($0), UTF8ToString($1)); }, kind.c_str(), data.c_str());
#else
    if (web_on_event) web_on_event(kind, data);
#endif
}

void web_answer(const std::string &answer)
{
    { std::lock_guard<std::mutex> l(g_mutex); g_answer = answer; g_answered = true; }
    g_cv.notify_all();
}

void Host::attach(JavaVM *, jobject) {}
JNIEnv *Host::env() { return nullptr; }
void Host::log(const std::string &msg) { fprintf(stderr, "engine: %s\n", msg.c_str()); }
#if defined(__EMSCRIPTEN__) && !defined(__EMSCRIPTEN_PTHREADS__)
// Without threads no message reaches the engine while it works. But it can look whether an address the page made still exists: "Cancel" takes it away.
EM_JS(int, web_wants_out, (), { return Module.wantsOut && Module.wantsOut() ? 1 : 0; });
#endif
void Host::event(const std::string &kind, const json &data)
{
    web_emit(kind, data.dump(-1, ' ', false, json::error_handler_t::replace));
#if defined(__EMSCRIPTEN__) && !defined(__EMSCRIPTEN_PTHREADS__)
    if (kind == "progress" && data.value("percent", 0) < 100 && !data.value("cancel", std::string()).empty() && web_wants_out()) Core::get().call(data["cancel"], json::object());
#endif
}

// Without threads nothing can wait for an answer. The page is told what was asked, what is taken for the answer meanwhile, and where the
// command began; when the person says something else it takes the command back and gives it once more, together with the answers.
static std::deque<json> g_ready;
static size_t           g_began{0};
void                    web_command_begins() { g_began = Plater::get().taken(); }
static Commands ready_answers({{"host.answers", [](const json &a) -> json {
                                    g_ready.clear();
                                    for (const json &x : a.at("answers")) g_ready.push_back(x);
                                    return nullptr;
                                }},
                               {"host.back", [](const json &a) -> json {
                                    Plater::get().take_back(a.at("to").get<size_t>());
                                    return Plater::get().state();
                                }}});

json Host::ask(const json &request)
{
#ifdef __EMSCRIPTEN_PTHREADS__
    if (!emscripten_is_main_runtime_thread()) {
        std::unique_lock<std::mutex> l(g_mutex);
        g_answered = false;
        web_emit("ask", request.dump(-1, ' ', false, json::error_handler_t::replace));
        g_cv.wait(l, [] { return g_answered; });
        json out = json::parse(g_answer, nullptr, false);
        return out.is_discarded() ? json::object() : out;
    }
#endif
    if (!g_ready.empty()) {
        json r = g_ready.front();
        g_ready.pop_front();
        return r;
    }
    json q = request;
    q["began"] = g_began;
    web_emit("not_asked", q.dump(-1, ' ', false, json::error_handler_t::replace));
    return json::object();
}

#ifndef __EMSCRIPTEN__
void (*web_on_event)(const std::string &, const std::string &) = nullptr;
#endif

} // namespace orca

namespace Slic3r { namespace GUI {

// as in ../core/src/Host.cpp
int host_message_dialog(const std::string &message, const std::string &caption, long style, const std::string &yes_label,
                        const std::string &no_label, const std::string &ok_label, bool dsa_button, bool *dsa_checked,
                        const std::string &dsa_label)
{
    orca::json buttons = orca::json::array();
    if (style & wxYES) buttons.push_back({{"id", wxID_YES}, {"label", yes_label.empty() ? I18N::translate_utf8("Yes") : yes_label}});
    if (style & wxNO) buttons.push_back({{"id", wxID_NO}, {"label", no_label.empty() ? I18N::translate_utf8("No") : no_label}});
    if (style & wxOK) buttons.push_back({{"id", wxID_OK}, {"label", ok_label.empty() ? I18N::translate_utf8("OK") : ok_label}});
    if (style & wxCANCEL) buttons.push_back({{"id", wxID_CANCEL}, {"label", I18N::translate_utf8("Cancel")}});
    const char *icon = (style & wxICON_ERROR) ? "error" : (style & wxICON_WARNING) ? "warning" : (style & wxICON_QUESTION) ? "question" : "info";
    // closed without a button: nothing happens where that can be chosen, as wxWidgets does it. "No" can mean to throw something away.
    const int def = (style & wxCANCEL) ? wxID_CANCEL : (style & wxNO) ? wxID_NO : wxID_OK;
    orca::json ans = orca::Host::ask({{"taken", def}, {"kind", "message"}, {"message", message}, {"caption", caption}, {"icon", icon},
                                      {"buttons", buttons}, {"dsa", dsa_button}, {"dsa_label", dsa_label}});
    if (dsa_checked)
        *dsa_checked = ans.value("dsa", false);
    return ans.value("id", def);
}

}} // namespace Slic3r::GUI
