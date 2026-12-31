package android.content.pm

import android.content.Intent

class ApplicationInfo(@JvmField val nativeLibraryDir: String)
class PackageInfo(@JvmField val lastUpdateTime: Long, @JvmField val versionName: String)
class ActivityInfo(@JvmField val packageName: String, @JvmField val name: String)
class ResolveInfo(@JvmField val activityInfo: ActivityInfo)
class InstallSourceInfo { val installingPackageName: String? = null }

open class PackageManager(private val info: PackageInfo) {
    fun getPackageInfo(name: String, flags: Int) = info
    /** the file manager */
    fun queryIntentActivities(i: Intent, flags: Int): List<ResolveInfo> = listOf(ResolveInfo(ActivityInfo("files", "files")))
    fun getLaunchIntentForPackage(name: String): Intent? = Intent("restart")
    fun getInstallerPackageName(name: String): String? = null
    fun getInstallSourceInfo(name: String) = InstallSourceInfo()
}
