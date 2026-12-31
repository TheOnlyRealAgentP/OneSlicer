// The program's side of the core: callbacks into Kotlin (org.orcaport.mobile.engine.Host), or into a program that uses
// the plain C interface (include/core_api.h).
#pragma once
#include <jni.h>
#include <string>
#include <nlohmann/json.hpp>

namespace orca {

using json = nlohmann::json;
}
struct core_host;
namespace orca {

class Host
{
public:
    static void attach(JavaVM *vm, jobject host);   // host: global ref, kept for the process lifetime
    static void attach(const core_host *host);      // the plain C interface; null: nobody

    // An event for the UI (progress, notifications, state changes). Any thread.
    static void event(const std::string &kind, const json &data);
    // A modal question; blocks the calling thread until the user answers. Returns the chosen button id.
    static json ask(const json &request);
    static void log(const std::string &msg);

private:
    static JNIEnv *env();
};

} // namespace orca
