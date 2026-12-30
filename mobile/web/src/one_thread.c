// A page without shared memory has one thread. What the engine starts on the side there (the timed backup, the log writer) gets a thread
// that never runs, instead of an error that would end the engine; everything that matters runs in place (see Slicer.cpp, Thumbnails.cpp).
#include <pthread.h>
int pthread_setname_np(pthread_t t, const char *name) { return 0; }   // names of threads: nobody sees them here
#ifndef __EMSCRIPTEN_PTHREADS__
int pthread_create(pthread_t *restrict t, const pthread_attr_t *restrict a, void *(*f)(void *), void *restrict arg) { *t = (pthread_t)1; return 0; }
int pthread_detach(pthread_t t) { return 0; }
int pthread_join(pthread_t t, void **r) { return 0; }
#endif
