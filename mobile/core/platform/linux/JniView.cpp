// The 3D view for a Java desktop program: drawn into memory (Offscreen.hpp), handed over in a direct ByteBuffer.
// Android's GLSurfaceView makes the context itself and calls glCreated, glResize and glDraw (Jni.cpp). Here glOpen makes
// it, the first two have nothing left to do, and glDraw draws into memory: the screens' Kotlin stays the same for both.
// All on one thread. In Kotlin, beside the others in org.orcaport.mobile.engine.Native:
//
//     @JvmStatic external fun glOpen(width: Int, height: Int): String?             null: ready, else the reason
//     @JvmStatic external fun glSize(width: Int, height: Int): Boolean             false: too big, nothing changed
//     @JvmStatic external fun glName(): String                                     what draws it
//     @JvmStatic external fun glRead(rgba: java.nio.ByteBuffer, wait: Boolean): Boolean
//     @JvmStatic external fun glClose()
//
// glRead gives RGBA, the top row first, width * height * 4 bytes, no transparency. wait = true: the frame just drawn.
// wait = false does not wait for the graphics card and gives the frame before it: for a moving picture; read once more
// with true when it stands still.
#include <jni.h>

#include "JniText.hpp"
#include "Offscreen.hpp"

using orca::Offscreen;

#define VP(type, name) extern "C" JNIEXPORT type JNICALL Java_org_orcaport_mobile_engine_Native_##name

VP(jstring, glOpen)(JNIEnv *env, jclass, jint width, jint height)
{
    std::string reason;
    try {
        reason = Offscreen::get().open(width, height);
    } catch (const std::exception &ex) {
        reason = ex.what();
    }
    return reason.empty() ? nullptr : orca::to_java(env, reason);
}
VP(jboolean, glSize)(JNIEnv *, jclass, jint width, jint height) { return Offscreen::get().resize(width, height); }
VP(void, glCreated)(JNIEnv *, jclass) {}
VP(void, glResize)(JNIEnv *, jclass, jint, jint) {}
VP(jboolean, glDraw)(JNIEnv *, jclass) { return Offscreen::get().draw(); }
VP(jstring, glName)(JNIEnv *env, jclass) { return orca::to_java(env, Offscreen::get().renderer()); }
VP(jboolean, glRead)(JNIEnv *env, jclass, jobject buffer, jboolean wait)
{
    void       *p = buffer ? env->GetDirectBufferAddress(buffer) : nullptr;
    const jlong n = p ? env->GetDirectBufferCapacity(buffer) : 0;
    if (!p || n <= 0) return false;
    return wait ? Offscreen::get().read(p, size_t(n)) : Offscreen::get().read_previous(p, size_t(n));
}
VP(void, glClose)(JNIEnv *, jclass) { Offscreen::get().close(); }
