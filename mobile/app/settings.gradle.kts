pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "OrcaSlicerMobile"
include(":app")
include(":desk")   // the program for Linux: the same screens as the app, on a desktop
include(":ui")   // the new screens, for Android and Linux (Compose Multiplatform)
if (providers.gradleProperty("play").isPresent) include(":data")
