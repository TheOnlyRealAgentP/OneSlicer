pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "OrcaSlicerMobile"
include(":app")
if (providers.gradleProperty("play").isPresent) include(":data")
