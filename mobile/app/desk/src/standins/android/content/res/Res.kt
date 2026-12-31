package android.content.res

class Configuration { @JvmField var screenWidthDp = 1280; @JvmField var screenHeightDp = 800; @JvmField var densityDpi = 160; @JvmField var uiMode = 0; @JvmField var orientation = 2
    companion object { const val UI_MODE_NIGHT_MASK = 48; const val UI_MODE_NIGHT_YES = 32; const val ORIENTATION_LANDSCAPE = 2 } }
class Resources { val displayMetrics = android.util.DisplayMetrics(); val configuration = Configuration() }
