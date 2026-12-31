// Android's log functions, to the browser's console.
#pragma once
#include <cstdarg>
#include <cstdio>
enum { ANDROID_LOG_INFO = 4, ANDROID_LOG_WARN = 5, ANDROID_LOG_ERROR = 6 };
inline int __android_log_write(int, const char *tag, const char *text) { return fprintf(stderr, "%s: %s\n", tag, text); }
inline int __android_log_print(int, const char *tag, const char *fmt, ...)
{
    va_list a; va_start(a, fmt);
    fprintf(stderr, "%s: ", tag); vfprintf(stderr, fmt, a); fputc('\n', stderr);
    va_end(a);
    return 0;
}
