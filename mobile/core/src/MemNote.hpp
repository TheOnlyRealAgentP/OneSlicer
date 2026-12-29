// Memory at the steps of a slice, in the log. Only in builds configured with -DORCA_MEM_LOG=ON.
#pragma once
#ifdef ORCA_MEM_LOG
#include <android/log.h>
#include <malloc.h>
#include <cstdio>
#include <cstring>
namespace orca {
inline void mem_note(const char *step, size_t count = 0)
{
    long rss = 0, hwm = 0, anon = 0;
    if (FILE *f = fopen("/proc/self/status", "r")) {
        char line[256];
        while (fgets(line, sizeof line, f)) {
            if (!strncmp(line, "VmRSS:", 6)) rss = atol(line + 6);
            else if (!strncmp(line, "VmHWM:", 6)) hwm = atol(line + 6);
            else if (!strncmp(line, "RssAnon:", 8)) anon = atol(line + 8);
        }
        fclose(f);
    }
    const struct mallinfo m = mallinfo();
    __android_log_print(ANDROID_LOG_INFO, "memnote", "%-24s rss %4ld anon %4ld peak %4ld heap %4zu MB  n=%zu", step, rss / 1024, anon / 1024, hwm / 1024, size_t(m.uordblks) >> 20, count);
}
}
#define MEM_NOTE(...) ::orca::mem_note(__VA_ARGS__)
#else
#define MEM_NOTE(...) ((void) 0)
#endif
