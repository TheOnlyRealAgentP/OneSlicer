// The Rust crate pluginkit (src/ffi.rs): everything around plugins that is not Python.
#pragma once
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// a command: {"ok": ...} or {"error": "..."}; the text goes back with pk_free
char       *pk_call(const char *cmd, const char *args_json);
void        pk_free(char *);
const char *pk_command(int n);   // the names of all commands, null at the end

// the watch over running plugins (guard.rs). thread: PyThread_get_thread_ident of the thread that runs the plugin
enum { PK_ENGINE = 0, PK_SLICING = 1, PK_LOADING = 2, PK_OTHER = 3 };
void     pk_guard_start(void (*interrupt)(uint64_t thread), void (*tell)(const char *event_json));
uint64_t pk_begin(const char *plugin, const char *what, int lane, uint64_t thread);
int      pk_end(uint64_t id);    // 0: ended by itself, 1: stopped, 2: the slicing was canceled, 3: too much memory
void     pk_pause(uint64_t thread);
void     pk_resume(uint64_t thread);
int      pk_must_stop(uint64_t thread);
uint64_t pk_refused(void);       // how often memory was refused so far

void pk_print(const char *plugin, int error, const char *data, size_t n);

// for PyMem_SetAllocator and PyObject_SetArenaAllocator
void *pk_malloc(void *ctx, size_t n);
void *pk_calloc(void *ctx, size_t n, size_t size);
void *pk_realloc(void *ctx, void *p, size_t n);
void  pk_mfree(void *ctx, void *p);
void *pk_block(void *ctx, size_t n);
void  pk_unblock(void *ctx, void *p, size_t n);

#ifdef __cplusplus
}
#endif
