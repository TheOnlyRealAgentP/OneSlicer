// The screens: theme, parts, icons and every page, in common code for Android and Linux. What only one system can do
// (3D view, web page, file picker, permissions) comes in through the small interfaces in bench/platform.
plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("com.android.kotlin.multiplatform.library")
    id("org.jetbrains.compose")
    id("org.jetbrains.kotlin.plugin.compose")
}

val composeVersion = "1.12.2"

kotlin {
    android {
        namespace = "bench.ui"
        compileSdk = 37
        minSdk = 28
        androidResources { enable = true }
        compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 }
    }
    jvm("desktop") {
        compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 }
    }
    sourceSets {
        commonMain.dependencies {
            api("org.jetbrains.compose.runtime:runtime:$composeVersion")
            api("org.jetbrains.compose.foundation:foundation:$composeVersion")
            api("org.jetbrains.compose.ui:ui:$composeVersion")
            implementation("org.jetbrains.compose.components:components-resources:$composeVersion")
        }
        // the same Kotlin for both: the way to the Rust library
        androidMain { kotlin.srcDir("src/jvmShared/kotlin") }
        getByName("desktopMain") {
            kotlin.srcDir("src/jvmShared/kotlin")
            // the pretend engine is only for pictures, tests and trying the screens; the app on Android never sees it
            kotlin.srcDir("src/demo/kotlin"); resources.srcDir("src/demo/resources")
            dependencies { implementation("org.jetbrains.compose.desktop:desktop-jvm-linux-x64:$composeVersion") }
        }
        getByName("desktopTest").dependencies {
            implementation(kotlin("test")); implementation(kotlin("test-junit"))
            implementation("org.jetbrains.compose.ui:ui-test:$composeVersion")
            implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.9.0")
        }
    }
}

// ---- the Rust library beside the screens ----
val rust = rootDir.resolve("../lookkit")
val lookkit = tasks.register<Exec>("lookkit") {
    description = "Builds lookkit for this computer"
    workingDir = rust
    commandLine("${System.getProperty("user.home")}/.cargo/bin/cargo", "build", "--release", "--lib", "-j4", "-q")
}
val lookkitFile = rust.resolve("target/release/liblookkit.so").path

// the plugin commands (work/orca/src/pluginkit) as a small program, for the tests of the plugin pages
val pluginkit = rootDir.resolve("../../work/orca/src/pluginkit")
val serve = tasks.register<Exec>("pluginkit") {
    description = "Builds the plugin commands for this computer"
    workingDir = pluginkit
    commandLine("${System.getProperty("user.home")}/.cargo/bin/cargo", "build", "--example", "serve", "-j4", "-q")
}

tasks.withType<Test>().configureEach {
    dependsOn(lookkit, serve)
    systemProperty("plugins.serve", pluginkit.resolve("target/debug/examples/serve").path)
    maxHeapSize = "640m"
    systemProperty("lookkit.path", lookkitFile)
    systemProperty("shots.only", providers.gradleProperty("shots").getOrElse(""))
    systemProperty("shots.out", providers.gradleProperty("shotsOut").getOrElse(""))
    systemProperty("shots.keep", providers.gradleProperty("shotsKeep").isPresent)
    systemProperty("shots.cache", layout.buildDirectory.dir("scene-cache").get().asFile.path)
    outputs.upToDateWhen { false }
    testLogging { exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL; events("failed") }
}
tasks.register<JavaExec>("tryIt") {
    description = "Opens the screens in a window, with a pretend engine"
    dependsOn(lookkit)
    mainClass = "bench.TryKt"
    val main = kotlin.targets.getByName("desktop").compilations.getByName("main")
    classpath(main.output.allOutputs, main.runtimeDependencyFiles)
    systemProperty("lookkit.path", lookkitFile)
}

compose.resources {
    packageOfResClass = "bench.res"
    publicResClass = false
    generateResClass = always
}
