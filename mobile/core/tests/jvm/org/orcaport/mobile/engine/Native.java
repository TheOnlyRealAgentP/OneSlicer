package org.orcaport.mobile.engine;

/** The entry points of liborcacore.so the test uses; the app's own list is Native.kt. */
public class Native {
    public static native String init(Host host, String resources, String data, String language);
    public static native String call(String cmd, String args);
    public static native String tr(String s, String ctx);
    public static native void glCreated();
    public static native String glOpen(int width, int height);
    public static native boolean glSize(int width, int height);
    public static native boolean glDraw();
    public static native boolean glRead(java.nio.ByteBuffer rgba, boolean wait);
    public static native void glClose();
    public static native void vpPreview(boolean on, int plate);
}
