// The plain C interface (include/core_api.h).
#include "core_api.h"

#include <atomic>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <map>
#include <string>

#include "Core.hpp"
#include "Gizmos.hpp"
#include "Host.hpp"
#include "I18n.hpp"
#include "LayersEditing.hpp"
#include "Offscreen.hpp"
#include "Preview.hpp"
#include "Viewport.hpp"

using orca::json;

namespace orca {
extern std::atomic<bool> shift_down;           // Gizmos.cpp
extern std::atomic<bool> single_sided_scale;
}

static char *copy(const std::string &s)
{
    char *out = static_cast<char *>(std::malloc(s.size() + 1));
    if (out) std::memcpy(out, s.c_str(), s.size() + 1);
    return out;
}

static std::string text(const char *s) { return s ? s : ""; }

// runs a command and packs what it gives, or why it failed
template<class F> static char *answer(F &&command)
{
    json out;
    try {
        out = {{"ok", command()}};
    } catch (const std::exception &ex) {
        out = {{"error", ex.what()}};
    } catch (...) {
        out = {{"error", "unknown error"}};
    }
    return copy(out.dump(-1, ' ', false, json::error_handler_t::replace));
}

static json parse_args(const char *args)
{
    if (!args || !*args) return json::object();
    json a = json::parse(args, nullptr, false);
    if (!a.is_object()) throw orca::CommandError("the arguments are not a JSON object");
    return a;
}

// --------------------------------------------------------------------------------------------------------------- view

static json camera(const json &a)
{
    orca::Viewport &v = orca::Viewport::get();
    if (!a.empty()) {
        orca::Camera c = v.camera();
        c.azimuth   = a.value("azimuth", c.azimuth);
        c.elevation = a.value("elevation", c.elevation);
        c.distance  = a.value("distance", c.distance);
        c.ortho     = a.value("ortho", c.ortho);
        if (a.contains("target")) c.target = {a["target"].at(0).get<double>(), a["target"].at(1).get<double>(), a["target"].at(2).get<double>()};
        v.set_camera(c);
    }
    const orca::Camera c = v.camera();
    return {{"azimuth", c.azimuth}, {"elevation", c.elevation}, {"distance", c.distance}, {"ortho", c.ortho},
            {"target", {c.target.x(), c.target.y(), c.target.z()}}, {"width", c.width}, {"height", c.height}};
}

static const std::map<std::string, std::function<json(const json &)>> &view_actions()
{
    using orca::Viewport;
    auto x = [](const json &a) { return a.value("x", 0.); };
    auto y = [](const json &a) { return a.value("y", 0.); };
    static const std::map<std::string, std::function<json(const json &)>> map{
        {"orbit", [](const json &a) -> json { Viewport::get().orbit(a.value("dx", 0.), a.value("dy", 0.)); return nullptr; }},
        {"pan", [](const json &a) -> json { Viewport::get().pan(a.value("dx", 0.), a.value("dy", 0.)); return nullptr; }},
        {"zoom", [](const json &a) -> json { Viewport::get().zoom(a.value("factor", 1.), a.value("x", -1.), a.value("y", -1.)); return nullptr; }},
        {"pick", [=](const json &a) -> json { return Viewport::get().pick(x(a), y(a)); }},
        {"paint_tap", [=](const json &a) -> json { return Viewport::get().paint_tap(x(a), y(a)); }},
        {"com_tap", [=](const json &a) -> json { return Viewport::get().center_of_mass_tap(x(a), y(a)); }},
        {"drag_start", [=](const json &a) -> json { return Viewport::get().drag_start(x(a), y(a)); }},
        {"drag_move", [=](const json &a) -> json { Viewport::get().drag_move(x(a), y(a)); return nullptr; }},
        {"drag_end", [](const json &) -> json { return Viewport::get().drag_end(); }},
        {"layers_press", [=](const json &a) -> json { return orca::LayersEditing::get().press(x(a), y(a)); }},
        {"layers_move", [=](const json &a) -> json { orca::LayersEditing::get().move(x(a), y(a)); return nullptr; }},
        {"layers_release", [](const json &) -> json { orca::LayersEditing::get().release(); return nullptr; }},
        {"nav_touch", [=](const json &a) -> json { return Viewport::get().navigator_touch(float(x(a)), float(y(a)), a.value("action", 0)); }},
        {"view", [](const json &a) -> json { Viewport::get().set_view(a.value("name", std::string("iso"))); return nullptr; }},
        {"zoom_to", [](const json &a) -> json { Viewport::get().zoom_to(a.value("what", std::string("plate"))); return nullptr; }},
        {"preview", [](const json &a) -> json {
            const bool on = a.value("on", true);
            Viewport::get().set_preview(on);
            if (on) orca::Preview::get().show_plate(a.value("plate", 0));
            return nullptr;
        }},
        {"preview_set", [](const json &a) -> json { orca::Preview::get().set(a); return nullptr; }},
        {"overlay", [](const json &) -> json { return Viewport::get().overlay(); }},
        {"camera", camera},
        {"ui_scale", [](const json &a) -> json { orca::Gizmos::get().set_ui_scale(a.value("scale", 1.f)); return nullptr; }},
        {"shift", [](const json &a) -> json { orca::shift_down = a.value("down", false); return nullptr; }},
        {"single_sided", [](const json &a) -> json { orca::single_sided_scale = a.value("on", false); return nullptr; }},
    };
    return map;
}

// ----------------------------------------------------------------------------------------------------------- interface

#define CORE_API extern "C" __attribute__((visibility("default")))

CORE_API int core_api_version(void) { return CORE_API_VERSION; }

CORE_API void core_set_host(const core_host *host) { orca::Host::attach(host); }

CORE_API void core_answer(void *to, const char *text)
{
    if (to && text) *static_cast<std::string *>(to) = text;
}

CORE_API char *core_init(const char *resources_dir, const char *data_dir, const char *language)
{
    return answer([&] {
        if (!resources_dir || !*resources_dir || !data_dir || !*data_dir) throw orca::CommandError("the resources and data folders are needed");
        return orca::Core::get().init(resources_dir, data_dir, language ? language : "en");
    });
}

CORE_API char *core_call(const char *command, const char *args_json)
{
    return answer([&] { return orca::Core::get().call(text(command), parse_args(args_json)); });
}

CORE_API char *core_call_pure(const char *command, const char *args_json)
{
    return answer([&] { return orca::Core::call_pure(text(command), parse_args(args_json)); });
}

CORE_API char *core_translate(const char *s, const char *context)
{
    return copy(context && *context ? orca::translate_ctx(text(s), context) : orca::translate(text(s)));
}

CORE_API void core_free(char *s) { std::free(s); }

CORE_API char *core_view_open(int width, int height)
{
    std::string reason;
    try {
        reason = orca::Offscreen::get().open(width, height);
    } catch (const std::exception &ex) {
        reason = ex.what();
    }
    return reason.empty() ? nullptr : copy(reason);
}

CORE_API int core_view_resize(int width, int height) { return orca::Offscreen::get().resize(width, height); }

CORE_API int core_view_draw(void)
{
    if (!orca::Offscreen::get().is_open()) return -1;
    try {
        return orca::Offscreen::get().draw();
    } catch (const std::exception &ex) {
        orca::Host::log(std::string("drawing: ") + ex.what());
        return 0;
    }
}

CORE_API int core_view_read(void *pixels, size_t size) { return pixels && orca::Offscreen::get().read(pixels, size); }
CORE_API int core_view_read_previous(void *pixels, size_t size) { return pixels && orca::Offscreen::get().read_previous(pixels, size); }
CORE_API const char *core_view_renderer(void) { return orca::Offscreen::get().renderer().c_str(); }
CORE_API void core_view_close(void) { orca::Offscreen::get().close(); }

CORE_API char *core_view(const char *action, const char *args_json)
{
    return answer([&]() -> json {
        auto it = view_actions().find(text(action));
        if (it == view_actions().end()) throw orca::CommandError("unknown view action " + text(action));
        return it->second(parse_args(args_json));
    });
}
