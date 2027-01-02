// The program for Linux: the app's own screens (../app), compiled once more for the Java machine. src/standins has the few
// Android classes they name, made of what a Linux desktop offers; src/main has the window and the desktop's own parts.
plugins {
    id("org.jetbrains.kotlin.jvm")
    id("org.jetbrains.compose")
    id("org.jetbrains.kotlin.plugin.compose")
}

val composeVersion = "1.12.2"
val android = rootDir.resolve("app")
// name and version have one place each: the app's build file and ../VERSION
val appBuild = android.resolve("build.gradle.kts").readText()
fun of(pattern: String) = Regex(pattern).find(appBuild)?.groupValues?.get(1) ?: error("not in app/build.gradle.kts: $pattern")
val appName = of("""manifestPlaceholders\["appLabel"\] = "([^"]+)"""")
val appVersion = rootDir.resolve("../VERSION").readText().trim().substringBefore(' ')

val constants = tasks.register("constants") {
    val out = layout.buildDirectory.dir("generated/constants").get().asFile
    val text = """package org.orcaport.mobile

object BuildConfig {
    const val APP_NAME = "$appName"
    /** folders, files and addresses are named after the program too */
    const val FOLDER = "${appName.lowercase()}"
    const val VERSION_NAME = "$appVersion"
    const val APPLICATION_ID = "${of("""applicationId = "([^"]+)"""")}"
    @JvmField val DEBUG = System.getProperty("app.debug") != null
}
"""
    inputs.property("text", text); outputs.dir(out)
    doLast { out.mkdirs(); out.resolve("BuildConfig.kt").writeText(text) }
}

kotlin {
    compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17; optIn.add("androidx.compose.ui.InternalComposeUiApi") }
    sourceSets.named("main") {
        kotlin.setSrcDirs(listOf("src/main", "src/standins", "src/orgjson", android.resolve("src/main/java"), constants))
        // Android's own: the desktop's version is in src/main
        kotlin.exclude("**/MainActivity.kt", "**/OrcaApp.kt", "**/DataFolderProvider.kt", "**/printers/AndroidPrinters.kt", "**/printers/UsbCables.kt", "**/printers/AndroidTags.kt", "**/plugins/AndroidPlugins.kt", "**/prepare/AndroidMemory.kt", "**/RestartActivity.kt", "**/printers/SendService.kt", "**/printers/StationService.kt", "**/ui/ModelsScreen.kt", "**/ui/SetupWizard.kt", "**/ui/SystemKey.kt", "**/card/AndroidCards.kt", "**/ui/HomeScreen.kt")
    }
}
sourceSets.main { resources.srcDir("src/resources") }   // the icon, made by lookkit (src/bin/logo.rs)
sourceSets.main { java.srcDir("src/orgjson") }   // Android's own org.json (Apache-2.0), one line changed: keys() says that they are texts
sourceSets.test { java.setSrcDirs(emptyList<String>()) }
kotlin.sourceSets.named("test") { kotlin.setSrcDirs(listOf("src/test")) }
java { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }

dependencies {
    implementation(project(":ui"))
    implementation("org.jetbrains.compose.desktop:desktop-jvm-linux-x64:$composeVersion")
    implementation("org.jetbrains.compose.material3:material3:1.9.0")
    implementation("org.jetbrains.compose.material:material-icons-extended:1.7.3")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-swing:1.10.2")
    testImplementation(kotlin("test-junit"))
}

// ---- the program as a folder: build/program/lib/*.jar ----
val program = tasks.register<Sync>("program") {
    description = "Collects the program and its libraries"
    from(tasks.named("jar")); from(configurations.runtimeClasspath)
    // the pretend engine's pictures and the like are in the ui module's own jar
    into(layout.buildDirectory.dir("program"))
}
tasks.withType<Test>().configureEach {
    maxHeapSize = "512m"; jvmArgs("--add-opens=java.base/java.io=ALL-UNNAMED")
    systemProperty("app.home", System.getProperty("app.home") ?: ""); systemProperty("app.quiet", "1")
    System.getenv("DESKKIT")?.let { systemProperty("deskkit.path", it) }
    testLogging { exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL; events("failed", "passed") }
}
