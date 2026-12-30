/*
 * The model sites (Printables, MakerWorld, ...): which links the slicer takes from their pages, and the words before a
 * print that was prepared by itself. Knows no network and no files. Any thread.
 */
#ifndef MODELSITES_H
#define MODELSITES_H
#ifdef __cplusplus
extern "C" {
#endif

/* Runs a command ("sites.list", "sites.take", "sites.trusted", "sites.name", "sites.notes"), arguments as JSON.
 * Returns {"ok": ...} or {"error": "..."}; give it back with modelsites_free_text. */
char *modelsites_call(const char *command, const char *arguments);
void  modelsites_free_text(char *text);

#ifdef __cplusplus
}
#endif
#endif
