// JNI entry points (Kotlin: org.orcaport.mobile.engine.Native). Commands take and return JSON;
// every result is {"ok": <value>} or {"error": "<message>"}.
#include <jni.h>

#include <android/log.h>
#include <exception>
#include <string>

#include "Core.hpp"
#include "Host.hpp"
#include "JniText.hpp"
#include "Platform.hpp"

using orca::json;

static JavaVM *g_vm = nullptr;

static std::string jstr(JNIEnv *env, jstring s) { return orca::from_java(env, s); }

static jstring out(JNIEnv *env, const json &j) { return orca::to_java(env, j.dump(-1, ' ', false, json::error_handler_t::replace)); }

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM *vm, void *)
{
    g_vm = vm;
    orca::platform::library_loaded();
    return JNI_VERSION_1_6;
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_orcaport_mobile_engine_Native_init(JNIEnv *env, jclass, jobject host, jstring resources, jstring data, jstring language)
{
    orca::Host::attach(g_vm, host);
    try {
        return out(env, {{"ok", orca::Core::get().init(jstr(env, resources), jstr(env, data), jstr(env, language))}});
    } catch (const std::exception &ex) {
        return out(env, {{"error", ex.what()}});
    }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_orcaport_mobile_engine_Native_call(JNIEnv *env, jclass, jstring cmd, jstring args)
{
    std::string c = jstr(env, cmd);
    try {
        json a = json::parse(jstr(env, args), nullptr, false);
        if (a.is_discarded()) a = json::object();
        return out(env, {{"ok", orca::Core::get().call(c, a)}});
    } catch (const std::exception &ex) {
        __android_log_print(ANDROID_LOG_WARN, "orcacore", "%s: %s", c.c_str(), ex.what());
        return out(env, {{"error", ex.what()}});
    }
}

extern "C" JNIEXPORT jstring JNICALL
Java_org_orcaport_mobile_engine_Native_pure(JNIEnv *env, jclass, jstring cmd, jstring args)
{
    std::string c = jstr(env, cmd);
    try {
        json a = json::parse(jstr(env, args), nullptr, false);
        if (a.is_discarded()) a = json::object();
        return out(env, {{"ok", orca::Core::call_pure(c, a)}});
    } catch (const std::exception &ex) {
        return out(env, {{"error", ex.what()}});
    }
}

// a plugin works on the engine thread now: touches on the 3D view would wait for it on the screen's thread
#include "PluginMaker.hpp"
extern "C" JNIEXPORT jboolean JNICALL Java_org_orcaport_mobile_engine_Native_pluginBusy(JNIEnv *, jclass) { return orca::plugin_holds_engine(); }

// the newest picture of a printer's camera (Printers.cpp): a JPEG or PNG, null when there is none
#include <vector>
namespace orca { std::vector<uint8_t> printers_take_picture(const std::string &id); }
extern "C" JNIEXPORT jbyteArray JNICALL
Java_org_orcaport_mobile_engine_Native_printerPicture(JNIEnv *env, jclass, jstring id)
{
    const std::vector<uint8_t> picture = orca::printers_take_picture(jstr(env, id));
    if (picture.empty()) return nullptr;
    const jsize size = jsize(picture.size());
    jbyteArray  r    = env->NewByteArray(size);
    if (r != nullptr) env->SetByteArrayRegion(r, 0, size, reinterpret_cast<const jbyte *>(picture.data()));
    return r;
}

// _L() for the app's own strings: the same gettext catalog as the engine (read-only once loaded, any thread)
#include "I18n.hpp"
extern "C" JNIEXPORT jstring JNICALL
Java_org_orcaport_mobile_engine_Native_tr(JNIEnv *env, jclass, jstring s, jstring ctx)
{
    const std::string msg = jstr(env, s);
    const std::string c   = ctx ? jstr(env, ctx) : std::string();
    const std::string r   = c.empty() ? orca::translate(msg) : orca::translate_ctx(msg, c);
    return orca::to_java(env, r);
}

// ---------------------------------------------------------------------------------------------------------------
// 3D view (Viewport.cpp, Preview.cpp). gl* run on the GL thread, vp* on the UI thread.
#include "Preview.hpp"
#include "Viewport.hpp"
#include "LayersEditing.hpp"
#include "Gizmos.hpp"

#define VP(name) extern "C" JNIEXPORT
using orca::Viewport;

#ifdef __ANDROID__   // Linux draws into memory: platform/linux/JniView.cpp
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_glCreated(JNIEnv *, jclass) { Viewport::get().gl_created(); }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_glResize(JNIEnv *, jclass, jint w, jint h) { Viewport::get().resize(w, h); }
VP() jboolean JNICALL Java_org_orcaport_mobile_engine_Native_glDraw(JNIEnv *, jclass) { return Viewport::get().draw(); }
#endif
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpOrbit(JNIEnv *, jclass, jdouble dx, jdouble dy) { Viewport::get().orbit(dx, dy); }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpPan(JNIEnv *, jclass, jdouble dx, jdouble dy) { Viewport::get().pan(dx, dy); }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpZoom(JNIEnv *, jclass, jdouble f, jdouble x, jdouble y) { Viewport::get().zoom(f, x, y); }
VP() jstring JNICALL Java_org_orcaport_mobile_engine_Native_vpPick(JNIEnv *env, jclass, jdouble x, jdouble y) { return out(env, Viewport::get().pick(x, y)); }
VP() jboolean JNICALL Java_org_orcaport_mobile_engine_Native_vpDragStart(JNIEnv *, jclass, jdouble x, jdouble y) { return Viewport::get().drag_start(x, y); }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpDragMove(JNIEnv *, jclass, jdouble x, jdouble y) { Viewport::get().drag_move(x, y); }
VP() jstring JNICALL Java_org_orcaport_mobile_engine_Native_vpDragEnd(JNIEnv *env, jclass) { return out(env, Viewport::get().drag_end()); }
// the variable layer height bar: a press starts editing at once (the desktop's mouse down + 100 ms timer)
VP() jboolean JNICALL Java_org_orcaport_mobile_engine_Native_vpLayersPress(JNIEnv *, jclass, jdouble x, jdouble y) { return orca::LayersEditing::get().press(x, y); }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpLayersMove(JNIEnv *, jclass, jdouble x, jdouble y) { orca::LayersEditing::get().move(x, y); }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpLayersRelease(JNIEnv *, jclass) { orca::LayersEditing::get().release(); }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpView(JNIEnv *env, jclass, jstring v) { Viewport::get().set_view(jstr(env, v)); }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpZoomTo(JNIEnv *env, jclass, jstring v) { Viewport::get().zoom_to(jstr(env, v)); }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpPreview(JNIEnv *, jclass, jboolean on, jint plate)
{
    Viewport::get().set_preview(on);
    if (on) orca::Preview::get().show_plate(plate);
}
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_previewSet(JNIEnv *env, jclass, jstring a)
{
    json j = json::parse(jstr(env, a), nullptr, false);
    if (!j.is_discarded()) orca::Preview::get().set(j);
}
VP() jstring JNICALL Java_org_orcaport_mobile_engine_Native_vpOverlay(JNIEnv *env, jclass) { return out(env, Viewport::get().overlay()); }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpFree(JNIEnv *, jclass, jdouble l, jdouble t, jdouble r, jdouble b) { Viewport::get().set_free(l, t, r, b); }
// where the camera is and the box of the selection: target, distance, azimuth, elevation, angle of view, orthographic,
// something selected, box low, box high
VP() jdoubleArray JNICALL Java_org_orcaport_mobile_engine_Native_vpCamera(JNIEnv *env, jclass)
{
    const orca::Camera c = Viewport::get().camera();
    const auto b = Viewport::get().selection_box();
    const double v[15] = {c.target.x(), c.target.y(), c.target.z(), c.distance, c.azimuth, c.elevation, c.fov, c.ortho ? 1. : 0., b.defined ? 1. : 0.,
                          b.defined ? b.min.x() : 0., b.defined ? b.min.y() : 0., b.defined ? b.min.z() : 0., b.defined ? b.max.x() : 0., b.defined ? b.max.y() : 0., b.defined ? b.max.z() : 0.};
    jdoubleArray a = env->NewDoubleArray(15);
    if (a) env->SetDoubleArrayRegion(a, 0, 15, v);
    return a;
}
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpUiScale(JNIEnv *, jclass, jfloat s) { orca::Gizmos::get().set_ui_scale(s); }
namespace orca { extern std::atomic<bool> shift_down; }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpShift(JNIEnv *, jclass, jboolean down) { orca::shift_down = down; }
namespace orca { extern std::atomic<bool> single_sided_scale; }
VP() void JNICALL Java_org_orcaport_mobile_engine_Native_vpSingleSided(JNIEnv *, jclass, jboolean on) { orca::single_sided_scale = on; }
VP() jboolean JNICALL Java_org_orcaport_mobile_engine_Native_vpComTap(JNIEnv *, jclass, jdouble x, jdouble y) { return Viewport::get().center_of_mass_tap(x, y); }
VP() jboolean JNICALL Java_org_orcaport_mobile_engine_Native_vpNavTouch(JNIEnv *, jclass, jfloat x, jfloat y, jint action) { return Viewport::get().navigator_touch(x, y, action); }
VP() jboolean JNICALL Java_org_orcaport_mobile_engine_Native_vpPaintTap(JNIEnv *, jclass, jdouble x, jdouble y) { return Viewport::get().paint_tap(x, y); }
