// Global objects inside this library (the engine's, Boost's, OpenCASCADE's) are never destroyed when the program ends: threads
// may still use them, and upstream's own order of destroying them frees models twice (_BBS_Backup_Manager). An app on
// Android just ends, too. Every registration inside the library comes here; what belongs to a thread is not affected.
__attribute__((visibility("hidden"))) int __cxa_atexit(void (*destroy)(void *), void *object, void *library) { (void) destroy; (void) object; (void) library; return 0; }
