#include "Host.hpp"

#include <android/log.h>

#include "PluginMaker.hpp"
#include "JniText.hpp"
#include "core_api.h"
#include "slic3r/GUI/I18N.hpp"
#include "slic3r/GUI/MsgDialog.hpp"

namespace orca {

static JavaVM   *g_vm         = nullptr;
static jobject   g_host       = nullptr;
static jmethodID g_on_event   = nullptr;
static jmethodID g_on_ask     = nullptr;
static core_host g_plain{};   // the plain C interface's callbacks
const core_host &plain_host() { return g_plain; }

// AttachCurrentThread wants JNIEnv ** in Android's jni.h and void ** in the others
#ifdef __ANDROID__
static JNIEnv **java_env(JNIEnv **e) { return e; }
#else
static void **java_env(JNIEnv **e) { return reinterpret_cast<void **>(e); }
#endif

void Host::attach(const core_host *host) { g_plain = host ? *host : core_host{}; }

void Host::attach(JavaVM *vm, jobject host)
{
    g_vm   = vm;
    JNIEnv *e = env();
    g_host = e->NewGlobalRef(host);
    jclass cls = e->GetObjectClass(g_host);
    g_on_event = e->GetMethodID(cls, "onEvent", "(Ljava/lang/String;Ljava/lang/String;)V");
    g_on_ask   = e->GetMethodID(cls, "onAsk", "(Ljava/lang/String;)Ljava/lang/String;");
}

namespace {
// Java keeps a record of every thread that called it. A thread of the engine that ends (each slicing run is one) lets
// go of it, or the records pile up and the program can never finish.
struct Attached
{
    bool yes{false};
    ~Attached() { if (yes) g_vm->DetachCurrentThread(); }
};
#if defined(__clang__)
[[clang::always_destroy]]
#endif
thread_local Attached t_attached;
}

JNIEnv *Host::env()
{
    JNIEnv *e = nullptr;
    // engine worker threads (slicing, TBB) attach once and stay attached until they end
    if (g_vm->GetEnv(reinterpret_cast<void **>(&e), JNI_VERSION_1_6) == JNI_EDETACHED)
        t_attached.yes = g_vm->AttachCurrentThreadAsDaemon(java_env(&e), nullptr) == JNI_OK;
    return e;
}

void Host::event(const std::string &kind, const json &data)
{
    if (g_plain.on_event) g_plain.on_event(g_plain.user, kind.c_str(), data.dump(-1, ' ', false, json::error_handler_t::replace).c_str());
    if (!g_host)
        return;
    JNIEnv *e = env();
    jstring k = to_java(e, kind);
    jstring d = to_java(e, data.dump(-1, ' ', false, json::error_handler_t::replace));
    e->CallVoidMethod(g_host, g_on_event, k, d);
    if (e->ExceptionCheck()) e->ExceptionClear();   // the screens' mistake must not end the engine's thread
    e->DeleteLocalRef(k);
    e->DeleteLocalRef(d);
}

json Host::ask(const json &request)
{
    PluginPause waiting;   // if a plugin asks, or something it does: the time until the answer is not its own
    std::string answer;
    if (g_plain.on_ask) g_plain.on_ask(g_plain.user, request.dump(-1, ' ', false, json::error_handler_t::replace).c_str(), &answer);
    else if (g_host) {
        JNIEnv *e = env();
        jstring r   = to_java(e, request.dump(-1, ' ', false, json::error_handler_t::replace));
        auto    ans = static_cast<jstring>(e->CallObjectMethod(g_host, g_on_ask, r));
        if (e->ExceptionCheck()) { e->ExceptionClear(); ans = nullptr; }   // counts as a closed dialog
        e->DeleteLocalRef(r);
        if (ans) {
            answer = from_java(e, ans);
            e->DeleteLocalRef(ans);
        }
    }
    json out = json::parse(answer, nullptr, false);
    return out.is_object() ? out : json::object();   // no answer: the dialog was closed
}

void Host::log(const std::string &msg) { __android_log_write(ANDROID_LOG_INFO, "orcacore", msg.c_str()); }

} // namespace orca

namespace Slic3r { namespace GUI {

int host_message_dialog(const std::string &message, const std::string &caption, long style, const std::string &yes_label,
                        const std::string &no_label, const std::string &ok_label, bool dsa_button, bool *dsa_checked,
                        const std::string &dsa_label)
{
    orca::json buttons = orca::json::array();
    if (style & wxYES) buttons.push_back({{"id", wxID_YES}, {"label", yes_label.empty() ? I18N::translate_utf8("Yes") : yes_label}});
    if (style & wxNO) buttons.push_back({{"id", wxID_NO}, {"label", no_label.empty() ? I18N::translate_utf8("No") : no_label}});
    if (style & wxOK) buttons.push_back({{"id", wxID_OK}, {"label", ok_label.empty() ? I18N::translate_utf8("OK") : ok_label}});
    if (style & wxCANCEL) buttons.push_back({{"id", wxID_CANCEL}, {"label", I18N::translate_utf8("Cancel")}});
    const char *icon = (style & wxICON_ERROR) ? "error" : (style & wxICON_WARNING) ? "warning" : (style & wxICON_QUESTION) ? "question" : "info";
    orca::json ans = orca::Host::ask({{"kind", "message"}, {"message", message}, {"caption", caption}, {"icon", icon},
                                      {"buttons", buttons}, {"dsa", dsa_button}, {"dsa_label", dsa_label}});
    if (dsa_checked)
        *dsa_checked = ans.value("dsa", false);
    // closed without a button: nothing happens where that can be chosen, as wxWidgets does it. "No" can mean to throw something away.
    int def = (style & wxCANCEL) ? wxID_CANCEL : (style & wxNO) ? wxID_NO : wxID_OK;
    return ans.value("id", def);
}

}} // namespace Slic3r::GUI
