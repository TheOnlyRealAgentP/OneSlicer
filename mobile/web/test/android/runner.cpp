// Runs the finished Android engine (liborcacore.so) from a shell, without the app: the same script of commands as ../../src/Main_web.cpp,
// to compare the print files. It plays the few Java calls the library makes.
// usage: runner LIB RESOURCES DATA SCRIPT
#include <jni.h>
#include <dlfcn.h>
#include <unistd.h>
#include <chrono>
#include <condition_variable>
#include <cstdarg>
#include <fstream>
#include <iostream>
#include <mutex>
#include <string>
#include <sys/resource.h>

static JNINativeInterface g_fn{};
static JNIInvokeInterface g_vm_fn{};
static JNIEnv g_env{&g_fn};
static JavaVM g_vm{&g_vm_fn};
static std::mutex g_m; static std::condition_variable g_cv; static bool g_done = false; static std::string g_last;
static jstring js(const std::string &s) { return reinterpret_cast<jstring>(new std::string(s)); }
static std::string &str(jobject o) { return *reinterpret_cast<std::string *>(o); }
static FILE *g_out;

static void on_event(const std::string &kind, const std::string &data)
{
    if (kind == "slice" && data.find("\"state\":\"progress\"") == std::string::npos) { fprintf(g_out, "event slice %s\n", data.c_str()); std::lock_guard<std::mutex> l(g_m); g_last = data; }
    if (kind == "slice_finished") { { std::lock_guard<std::mutex> l(g_m); g_done = true; } g_cv.notify_all(); }
}
int main(int argc, char **argv)
{
    if (argc < 5) return 2;
    g_out = fdopen(dup(1), "w"); setvbuf(g_out, nullptr, _IOLBF, 0);   // the library sends stdout to the log
    g_fn.NewStringUTF = [](JNIEnv *, const char *s) { return js(s); };
    g_fn.GetStringUTFChars = [](JNIEnv *, jstring s, jboolean *) { return str(s).c_str(); };
    g_fn.ReleaseStringUTFChars = [](JNIEnv *, jstring, const char *) {};
    g_fn.DeleteLocalRef = [](JNIEnv *, jobject) {};
    g_fn.NewGlobalRef = [](JNIEnv *, jobject o) { return o; };
    g_fn.GetObjectClass = [](JNIEnv *, jobject) { return reinterpret_cast<jclass>(1); };
    g_fn.GetMethodID = [](JNIEnv *, jclass, const char *n, const char *) { return reinterpret_cast<jmethodID>(std::string(n) == "onEvent" ? 1 : 2); };
    g_fn.CallVoidMethodV = [](JNIEnv *, jobject, jmethodID, va_list a) { jstring k = va_arg(a, jstring), d = va_arg(a, jstring); on_event(str(k), str(d)); };
    g_fn.CallObjectMethodV = [](JNIEnv *, jobject, jmethodID, va_list a) -> jobject { jstring q = va_arg(a, jstring); fprintf(g_out, "event not_asked %s\n", str(q).c_str()); return js("{}"); };
    g_vm_fn.GetEnv = [](JavaVM *, void **e, jint) -> jint { *e = &g_env; return JNI_OK; };
    g_vm_fn.AttachCurrentThread = [](JavaVM *, JNIEnv **e, void *) -> jint { *e = &g_env; return JNI_OK; };
    void *lib = dlopen(argv[1], RTLD_NOW);
    if (!lib) { fprintf(g_out, "%s\n", dlerror()); return 1; }
    auto load = reinterpret_cast<jint (*)(JavaVM *, void *)>(dlsym(lib, "JNI_OnLoad"));
    auto init = reinterpret_cast<jstring (*)(JNIEnv *, jclass, jobject, jstring, jstring, jstring)>(dlsym(lib, "Java_org_orcaport_mobile_engine_Native_init"));
    auto call = reinterpret_cast<jstring (*)(JNIEnv *, jclass, jstring, jstring)>(dlsym(lib, "Java_org_orcaport_mobile_engine_Native_call"));
    load(&g_vm, nullptr);
    std::ifstream in(argv[4]);
    for (std::string line; std::getline(in, line);) {
        if (line.empty() || line[0] == '#') continue;
        const size_t sp = line.find(' ');
        const std::string cmd = line.substr(0, sp), args = sp == std::string::npos ? "{}" : line.substr(sp + 1);
        g_done = false;
        const auto t0 = std::chrono::steady_clock::now();
        std::string r = cmd == "init" ? str(init(&g_env, nullptr, reinterpret_cast<jobject>(1), js(argv[2]), js(argv[3]), js("en"))) : str(call(&g_env, nullptr, js(cmd), js(args)));
        if (cmd == "slice.start" && r.find("\"ok\"") != std::string::npos) { std::unique_lock<std::mutex> l(g_m); g_cv.wait(l, [] { return g_done; }); r = g_last; }
        const double ms = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - t0).count();
        rusage u{}; getrusage(RUSAGE_SELF, &u);
        fprintf(g_out, "%s %.0f ms, peak %ld MB, %s\n", cmd.c_str(), ms, u.ru_maxrss / 1024, r.substr(0, 700).c_str());
    }
    fflush(g_out);
    _exit(0);
}
