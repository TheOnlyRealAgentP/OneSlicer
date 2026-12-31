package android.net.wifi

/** Nothing has to be held for a search in the local network on a desktop. */
class WifiManager {
    class MulticastLock { fun setReferenceCounted(on: Boolean) {}; fun acquire() {}; fun release() {}; val isHeld = false }
    fun createMulticastLock(tag: String) = MulticastLock()
}
