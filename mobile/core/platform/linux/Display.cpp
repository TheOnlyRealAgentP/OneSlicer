// The EGL display the core draws on without a window (Platform.hpp: offscreen_display). A computer can offer several:
// Mesa's, one for every graphics card, a slow one that draws with the processor. The first one with a graphics card
// that really works is taken, else the first that works at all.
#include "Platform.hpp"

#include <cstdlib>
#include <cstring>
#include <mutex>
#include <string>
#include <vector>

#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl3.h>
#include <android/log.h>

namespace orca { namespace platform {

namespace {

bool has(const char *list, const char *name)   // a whole word of a list of extensions
{
    const size_t n = std::strlen(name);
    for (const char *p = list; p && (p = std::strstr(p, name)); p += n)
        if ((p == list || p[-1] == ' ') && (p[n] == ' ' || p[n] == 0)) return true;
    return false;
}

// makes an OpenGL ES 3 context on the display and asks it for its name; empty: it does not work
std::string try_display(EGLDisplay d)
{
    if (d == EGL_NO_DISPLAY || !eglInitialize(d, nullptr, nullptr)) return {};
    const EGLint attrs[] = {EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT_KHR, EGL_RED_SIZE, 8,
                            EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8, EGL_ALPHA_SIZE, 8, EGL_DEPTH_SIZE, 24, EGL_NONE};
    const EGLint one_pixel[] = {EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE}, version[] = {EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE};
    std::string name;
    EGLConfig   config;
    EGLint      n = 0;
    eglBindAPI(EGL_OPENGL_ES_API);
    if (eglChooseConfig(d, attrs, &config, 1, &n) && n > 0) {
        EGLSurface s = eglCreatePbufferSurface(d, config, one_pixel);
        EGLContext c = eglCreateContext(d, config, EGL_NO_CONTEXT, version);
        if (s != EGL_NO_SURFACE && c != EGL_NO_CONTEXT && eglMakeCurrent(d, s, s, c)) {
            if (const GLubyte *r = glGetString(GL_RENDERER)) name = reinterpret_cast<const char *>(r);
            eglMakeCurrent(d, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        }
        if (c != EGL_NO_CONTEXT) eglDestroyContext(d, c);
        if (s != EGL_NO_SURFACE) eglDestroySurface(d, s);
    }
    return name;
}

bool is_software(const std::string &renderer)
{
    for (const char *s : {"llvmpipe", "softpipe", "swrast", "SwiftShader", "Software"})
        if (renderer.find(s) != std::string::npos) return true;
    return false;
}

EGLDisplay choose_display()
{
    const char *env  = std::getenv("CORE_GL");
    const bool  soft = env && std::strcmp(env, "software") == 0, hard = env && std::strcmp(env, "hardware") == 0;
    if (soft) ::setenv("LIBGL_ALWAYS_SOFTWARE", "1", 1);
    const char *client      = eglQueryString(EGL_NO_DISPLAY, EGL_EXTENSIONS);
    auto        get_display = reinterpret_cast<PFNEGLGETPLATFORMDISPLAYEXTPROC>(eglGetProcAddress("eglGetPlatformDisplayEXT"));
    std::vector<EGLDisplay> cards, processor;
    if (get_display && has(client, "EGL_EXT_platform_device")) {
        auto query  = reinterpret_cast<PFNEGLQUERYDEVICESEXTPROC>(eglGetProcAddress("eglQueryDevicesEXT"));
        auto string = reinterpret_cast<PFNEGLQUERYDEVICESTRINGEXTPROC>(eglGetProcAddress("eglQueryDeviceStringEXT"));
        EGLDeviceEXT devices[16];
        EGLint       n = 0;
        if (query && string && query(16, devices, &n))
            for (EGLint i = 0; i < n; ++i)
                (has(string(devices[i], EGL_EXTENSIONS), "EGL_MESA_device_software") ? processor : cards)
                    .push_back(get_display(EGL_PLATFORM_DEVICE_EXT, devices[i], nullptr));
    }
    std::vector<EGLDisplay> order;
    if (get_display && has(client, "EGL_MESA_platform_surfaceless") && !soft)   // the card the desktop uses
        order.push_back(get_display(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, nullptr));
    if (!soft) order.insert(order.end(), cards.begin(), cards.end());
    if (!hard) order.insert(order.end(), processor.begin(), processor.end());
    if (soft && get_display && has(client, "EGL_MESA_platform_surfaceless"))
        order.push_back(get_display(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, nullptr));
    order.push_back(eglGetDisplay(EGL_DEFAULT_DISPLAY));

    EGLDisplay  best = EGL_NO_DISPLAY;
    std::string name;
    for (EGLDisplay d : order) {
        const std::string r = try_display(d);
        if (r.empty() || (hard && is_software(r))) continue;
        if (best == EGL_NO_DISPLAY || !is_software(r)) { best = d; name = r; }
        if (soft || !is_software(r)) break;
    }
    for (EGLDisplay d : order)
        if (d != best && d != EGL_NO_DISPLAY) eglTerminate(d);
    __android_log_print(best == EGL_NO_DISPLAY ? ANDROID_LOG_ERROR : ANDROID_LOG_INFO, "orcacore-gl", "drawing with %s", best == EGL_NO_DISPLAY ? "nothing: OpenGL ES 3 does not work" : name.c_str());
    return best;
}

} // namespace

void *offscreen_display()
{
    static std::once_flag once;
    static EGLDisplay     display = EGL_NO_DISPLAY;
    std::call_once(once, [] { display = choose_display(); });
    return display;
}

}} // namespace orca::platform
