// Two threads ask the slicer for the same new plate at the same moment: both have to get the same entry.
// race LIB OFFSET_OF_get OFFSET_OF_slice OFFSET_OF_core_view_open (from nm)
#include <atomic>
#include <cstdio>
#include <cstdlib>
#include <unistd.h>
#include <dlfcn.h>
#include <thread>
int main(int, char **a)
{
    void *l = dlopen(a[1], RTLD_NOW | RTLD_LOCAL);
    if (!l) { printf("%s\n", dlerror()); return 2; }
    char *base = static_cast<char *>(dlsym(l, "core_view_open")) - strtoull(a[4], nullptr, 16);
    auto get = reinterpret_cast<void *(*)()>(base + strtoull(a[2], nullptr, 16));
    auto slice = reinterpret_cast<void *(*)(void *, int)>(base + strtoull(a[3], nullptr, 16));
    void *s = get();
    const int N = atoi(a[5]);
    slice(s, N);   // room for all: the list itself does not grow meanwhile
    std::atomic<int> at{-1}, ready{0};
    int two = 0;
    void *r[2];
    auto work = [&](int me) { for (int i = 0; i < N; ++i) { while (at.load() < i) {} r[me] = slice(s, i); ready++; while (at.load() == i) {} } };
    std::thread t1(work, 0), t2(work, 1);
    for (int i = 0; i < N; ++i) { ready = 0; at = i; while (ready.load() < 2) {} if (r[0] != r[1] || r[0] != slice(s, i)) ++two; }
    at = N;
    t1.join(); t2.join();
    printf("%d of %d plates were made twice\n", two, N);
    fflush(stdout);
    _exit(two != 0);
}
