/*
 * The print station: takes finished print files from our web page and prints them on the printers of the hub
 * (printers.h). It is off until "station.start". Commands and events: src/server/mod.rs and PRINTERS.md.
 */
#ifndef STATION_H
#define STATION_H
#include "printers.h"
#ifdef __cplusplus
extern "C" {
#endif

typedef struct station station;

/* Called from the station's own threads; it must not wait for anything. The texts are only valid during the call. */
typedef void (*station_event)(void *user, const char *kind, const char *json);

/* config: {"pages": ["https://...", ...], "folder": "...", "largest": bytes}. pages: where our web page stands; only these
 * may use the station, and the first is the one the picture code leads to. The hub has to outlive the station.
 * NULL when the config is of no use. */
station *station_new(const printers *hub, const char *config, station_event event, void *user);

/* Runs a command, arguments as JSON. Returns {"ok": ...} or {"error": {"kind", "text", "hint"}}; give it back with
 * station_free_text. Any thread, returns at once. */
char *station_call(const station *station, const char *command, const char *arguments);
void  station_free_text(char *text);

/* Switches it off and ends it. */
void station_free(station *station);

#ifdef __cplusplus
}
#endif
#endif
