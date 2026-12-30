/* Connections to 3D printers in the local network (Rust, src/printers). Commands and events are JSON, see PRINTERS.md. */
#ifndef PRINTERS_H
#define PRINTERS_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct printers printers;
/* Called from many threads, also at the same time. The texts and the picture are only valid during the call. */
typedef void (*printers_event)(void *user, const char *kind, const char *json);
typedef void (*printers_picture)(void *user, const char *id, const uint8_t *picture, size_t size);
/* config: {"client": "Name/1.0", "trust_file": "/path/printers.json"}, or NULL. The callbacks may be NULL. */
printers *printers_new(const char *config, printers_event event, printers_picture picture, void *user);
/* Returns at once: {"ok": ...} or {"error": {"kind", "text", "hint", "detail"}}. Any thread. Free it with printers_free_text. */
char *printers_call(const printers *hub, const char *command, const char *arguments);
void  printers_free_text(char *text);
/* Ends everything. No callback runs once this has returned. Not from inside a callback. */
void  printers_free(printers *hub);
#ifdef __cplusplus
}
#endif
#endif
