// android/log.h on Linux: to the program that uses the core (core_api.h: on_log), else to stderr.
#include <android/log.h>

#include <cstdarg>
#include <cstdio>
#include <string>

#include "core_api.h"

namespace orca { const core_host &plain_host(); }   // Host.cpp

extern "C" int __android_log_write(int priority, const char *tag, const char *text)
{
    const core_host &h = orca::plain_host();
    if (h.on_log) h.on_log(h.user, priority, tag ? tag : "", text ? text : "");
    else if (priority >= ANDROID_LOG_WARN) std::fprintf(stderr, "%s: %s\n", tag ? tag : "", text ? text : "");
    return 1;
}

extern "C" int __android_log_print(int priority, const char *tag, const char *format, ...)
{
    va_list args, again;
    va_start(args, format);
    va_copy(again, args);
    const int n = std::vsnprintf(nullptr, 0, format, args);
    va_end(args);
    std::string text(n > 0 ? size_t(n) + 1 : 1, '\0');
    if (n > 0) std::vsnprintf(text.data(), text.size(), format, again);
    va_end(again);
    return __android_log_write(priority, tag, text.c_str());
}
