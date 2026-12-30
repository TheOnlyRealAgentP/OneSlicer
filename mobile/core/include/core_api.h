/* The plain C interface of the core (liborcacore.so), for programs in any language: Rust uses it through the crate in
   rust/core-api. The Android and desktop apps have their own entry (Jni.cpp) to the same commands.

   All text is UTF-8. Commands take JSON and answer with JSON: {"ok": VALUE} or {"error": "TEXT"}. What core_* returns as
   char * belongs to the caller and is given back with core_free. No C++ exception leaves the library.

   Threads: core_init and core_call belong to one thread, the engine thread (as the desktop program has its UI thread).
   Long work (slicing) runs on the core's own threads and reports through events. An event "call_after" asks for the
   command "core.call_after" on the engine thread soon. The view functions belong to one other thread. */
#ifndef CORE_API_H
#define CORE_API_H

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

#define CORE_API_VERSION 1
int core_api_version(void);

/* What the core tells its program. Every pointer may be NULL. */
typedef struct core_host {
    void *user; /* handed to each call as it is */
    /* Something happened: progress, a new state. Comes from any thread, also while core_call runs; must be quick and
       must not call the core. */
    void (*on_event)(void *user, const char *kind, const char *json);
    /* A question to the user (a message box, unsaved changes). The core waits: answer with core_answer(answer, json)
       before returning, or return without it, which counts as closing the dialog. Mostly on the engine thread. */
    void (*on_ask)(void *user, const char *json, void *answer);
    /* A line for the log; level as in Android's log: 4 information, 5 warning, 6 error. NULL: written to stderr. */
    void (*on_log)(void *user, int level, const char *tag, const char *text);
} core_host;

/* Before core_init. The struct is copied. NULL: nobody listens. */
void core_set_host(const core_host *host);
void core_answer(void *answer, const char *json);

/* resources_dir: the resources folder; data_dir: settings, presets, logs, temporary files (made when missing);
   language: "en", "de", "zh_CN"; NULL: English. Once per process. */
char *core_init(const char *resources_dir, const char *data_dir, const char *language);
char *core_call(const char *command, const char *args_json);
/* commands that touch nothing shared: any thread, also while the engine waits for an answer */
char *core_call_pure(const char *command, const char *args_json);
/* a text in the chosen language (context may be NULL); any thread */
char *core_translate(const char *text, const char *context);
void  core_free(char *text);

/* The 3D view drawn into memory, without a window. All of these on one thread that does nothing else.
   core_view_open returns NULL when it is ready, else the reason (core_free it). CORE_GL=software in the environment
   draws with the processor. */
char *core_view_open(int width, int height);
int   core_view_resize(int width, int height);
/* one frame; 1: it is not finished (something is still loading or moving), draw again; 0: finished; -1: not open */
int   core_view_draw(void);
/* the frame drawn last: RGBA, top row first, width * 4 bytes a row; size: bytes at pixels; 1 when it was read */
int   core_view_read(void *pixels, size_t size);
/* the same for a moving picture: does not wait for the graphics card and gives the frame before; 0: there is none yet */
int   core_view_read_previous(void *pixels, size_t size);
/* the graphics card's name, for reports; valid until core_view_close */
const char *core_view_renderer(void);
void  core_view_close(void);

/* What hand and mouse do in the view, and what the app asks it. Any thread. JSON in, {"ok": ...} or {"error": ...} out.
     orbit {"dx","dy"}            pan {"dx","dy"}             zoom {"factor","x","y"}     (pixels)
     pick {"x","y"}               paint_tap {"x","y"}         com_tap {"x","y"}
     drag_start {"x","y"}         drag_move {"x","y"}         drag_end {}
     layers_press {"x","y"}       layers_move {"x","y"}       layers_release {}
     nav_touch {"x","y","action"} action: 0 down, 1 move, 2 up
     view {"name"}                iso, top, bottom, front, rear, left, right
     zoom_to {"what"}             plate, selection, all
     preview {"on","plate"}       the print's layers instead of the models
     preview_set {...}            layers, moves, view type, ... (Preview.cpp: apply)
     overlay {}                   where the plates' names go
     camera {}                    the camera now; with values: {"azimuth","elevation","distance","target","ortho"}
     ui_scale {"scale"}           shift {"down"}              single_sided {"on"} */
char *core_view(const char *action, const char *args_json);

#ifdef __cplusplus
}
#endif
#endif
