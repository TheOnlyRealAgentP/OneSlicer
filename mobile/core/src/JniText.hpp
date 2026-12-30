// Java text to UTF-8 and back. JNI's own "UTF" functions speak Java's modified form, in which a character outside the
// first 65536 (an emoji in a file name) is two others: the engine's JSON reader refuses it. So the UTF-16 is converted
// here. Half a pair, which no real text has, becomes the replacement character.
#pragma once
#include <jni.h>
#include <string>
#include <vector>

namespace orca {

inline std::string utf8_from_utf16(const jchar *s, size_t n)
{
    std::string out;
    out.reserve(n + n / 8);
    for (size_t i = 0; i < n; ++i) {
        unsigned c = s[i];
        if (c >= 0xD800 && c < 0xDC00 && i + 1 < n && s[i + 1] >= 0xDC00 && s[i + 1] < 0xE000) c = 0x10000 + ((c - 0xD800) << 10) + (s[++i] - 0xDC00);
        else if (c >= 0xD800 && c < 0xE000) c = 0xFFFD;
        if (c < 0x80) out += char(c);
        else if (c < 0x800) { out += char(0xC0 | c >> 6); out += char(0x80 | (c & 0x3F)); }
        else if (c < 0x10000) { out += char(0xE0 | c >> 12); out += char(0x80 | (c >> 6 & 0x3F)); out += char(0x80 | (c & 0x3F)); }
        else { out += char(0xF0 | c >> 18); out += char(0x80 | (c >> 12 & 0x3F)); out += char(0x80 | (c >> 6 & 0x3F)); out += char(0x80 | (c & 0x3F)); }
    }
    return out;
}

inline std::vector<jchar> utf16_from_utf8(const std::string &s)
{
    std::vector<jchar> out;
    out.reserve(s.size() + 1);
    const size_t n = s.size();
    for (size_t i = 0; i < n;) {
        const unsigned char b = static_cast<unsigned char>(s[i]);
        const size_t   more = b < 0x80 ? 0 : b >= 0xC2 && b < 0xE0 ? 1 : b >= 0xE0 && b < 0xF0 ? 2 : b >= 0xF0 && b < 0xF5 ? 3 : 4;
        unsigned       c    = more == 0 ? b : more == 1 ? b & 0x1F : more == 2 ? b & 0x0F : b & 0x07;
        bool           ok   = more < 4 && i + more < n;
        for (size_t k = 1; ok && k <= more; ++k) {
            const unsigned char t = static_cast<unsigned char>(s[i + k]);
            ok = (t & 0xC0) == 0x80;
            c  = c << 6 | (t & 0x3F);
        }
        ok = ok && !(more == 2 && (c < 0x800 || (c >= 0xD800 && c < 0xE000))) && !(more == 3 && (c < 0x10000 || c > 0x10FFFF));
        if (!ok) { out.push_back(0xFFFD); ++i; continue; }
        if (c < 0x10000) out.push_back(jchar(c));
        else { out.push_back(jchar(0xD800 + ((c - 0x10000) >> 10))); out.push_back(jchar(0xDC00 + ((c - 0x10000) & 0x3FF))); }
        i += more + 1;
    }
    return out;
}

inline std::string from_java(JNIEnv *env, jstring s)
{
    if (!s) return {};
    const jsize  n = env->GetStringLength(s);
    const jchar *c = env->GetStringChars(s, nullptr);
    if (!c) return {};
    std::string out = utf8_from_utf16(c, size_t(n));
    env->ReleaseStringChars(s, c);
    return out;
}

inline jstring to_java(JNIEnv *env, const std::string &s)
{
    const std::vector<jchar> u = utf16_from_utf8(s);
    static const jchar none = 0;
    return env->NewString(u.empty() ? &none : u.data(), jsize(u.size()));
}

} // namespace orca
