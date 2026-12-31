// The few EGL names the glue uses for its offscreen pictures, on a WebGL 2 context of an OffscreenCanvas that belongs to the calling
// thread (Emscripten's own EGL knows one context for the whole page).
#pragma once
#include <cstdint>
#include <emscripten.h>
#include <emscripten/html5_webgl.h>

typedef intptr_t EGLContext;
typedef intptr_t EGLSurface;
typedef intptr_t EGLDisplay;
typedef intptr_t EGLConfig;
typedef int32_t  EGLint;
typedef unsigned EGLBoolean;
#define EGL_TRUE 1
#define EGL_FALSE 0
#define EGL_NO_CONTEXT ((EGLContext) 0)
#define EGL_NO_SURFACE ((EGLSurface) 0)
#define EGL_NO_DISPLAY ((EGLDisplay) 0)
#define EGL_DEFAULT_DISPLAY 0
enum { EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT_KHR, EGL_RED_SIZE, EGL_GREEN_SIZE, EGL_BLUE_SIZE, EGL_ALPHA_SIZE,
       EGL_DEPTH_SIZE, EGL_NONE, EGL_WIDTH, EGL_HEIGHT, EGL_CONTEXT_CLIENT_VERSION };

EGLContext web_offscreen_context();   // src/Host_web.cpp
inline EGLDisplay eglGetDisplay(int) { return 1; }
inline EGLBoolean eglInitialize(EGLDisplay, EGLint *, EGLint *) { return EGL_TRUE; }
inline EGLBoolean eglChooseConfig(EGLDisplay, const EGLint *, EGLConfig *c, EGLint, EGLint *n) { *c = 1; *n = 1; return EGL_TRUE; }
inline EGLSurface eglCreatePbufferSurface(EGLDisplay, EGLConfig, const EGLint *) { return 1; }
inline EGLContext eglCreateContext(EGLDisplay, EGLConfig, EGLContext, const EGLint *) { return web_offscreen_context(); }
inline EGLBoolean eglMakeCurrent(EGLDisplay, EGLSurface, EGLSurface, EGLContext c) { return emscripten_webgl_make_context_current(EMSCRIPTEN_WEBGL_CONTEXT_HANDLE(c)) == EMSCRIPTEN_RESULT_SUCCESS; }
inline EGLContext eglGetCurrentContext() { return EGLContext(emscripten_webgl_get_current_context()); }
inline EGLint eglGetError() { return 0; }
