// One set of versions for both modules. Kotlin 2.4 is tested by its makers up to Android Gradle plugin 9.3 and Gradle 9.7;
// Compose 1.12 is the newest that needs no more than the installed Android platform 37.0.
plugins {
    id("com.android.application") version "9.3.3" apply false
    id("com.android.asset-pack") version "9.3.3" apply false
    id("com.android.kotlin.multiplatform.library") version "9.3.3" apply false
    id("org.jetbrains.kotlin.multiplatform") version "2.4.21" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
    id("org.jetbrains.compose") version "1.12.2" apply false
}
