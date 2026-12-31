package androidx.core.view

class BarsController { var isAppearanceLightStatusBars = false; var isAppearanceLightNavigationBars = false }
object WindowCompat { fun getInsetsController(window: Any, v: android.view.View) = BarsController() }
