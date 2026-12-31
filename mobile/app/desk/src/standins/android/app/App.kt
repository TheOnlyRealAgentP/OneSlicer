package android.app

abstract class Activity : android.content.Context() { val window: Any? = null; fun finish() {}; open fun finishAffinity() {} }
class UiModeManager { val contrast = 0f; companion object { const val MODE_NIGHT_YES = 2 } }
