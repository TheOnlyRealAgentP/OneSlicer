// OrcaSlicer for Android, native UI. The engine (liborcacore.so, from OrcaSlicer's libslic3r) and the generated
// assets are staged by mobile/build-mobile.sh into build/staging/<abi> before Gradle runs.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// ../../VERSION is the one place for the version of Android, Linux and the web page: "0.13.0 142", the second number is Android's
val appVersion = rootDir.resolve("../VERSION").readText().trim().substringBefore(' ')
val baseVersionCode = rootDir.resolve("../VERSION").readText().trim().substringAfter(' ').toInt()   // one code per processor type below
val staging = file("build/staging")
// -Pplay: the bundle for Google Play, both processor types in one file, the profiles and pages in a pack of their own (size limit)
val play = project.hasProperty("play")
// The key and its password come from outside this folder (SLICER_KEYSTORE, SLICER_KEY_PASSWORD)
val keystore = file(System.getenv("SLICER_KEYSTORE") ?: "no-key")
val keyPass = System.getenv("SLICER_KEY_PASSWORD") ?: ""

android {
    namespace = "org.orcaport.mobile"
    compileSdk = 37   // what the newer libraries are built with; targetSdk below decides how Android treats the app
    defaultConfig {
        applicationId = "io.github.theonlyrealagentp.slicer"
        manifestPlaceholders["appLabel"] = "OneSlicer"
        minSdk = 28
        targetSdk = 36
        versionName = appVersion
    }
    signingConfigs {
        if (keystore.exists()) create("orca") {
            storeFile = keystore; storePassword = keyPass; keyAlias = "slicer"; keyPassword = keyPass
        }
    }
    buildTypes {
        getByName("debug") {
            applicationIdSuffix = ".dev"   // side by side with an installed release
            signingConfigs.findByName("orca")?.let { signingConfig = it }
        }
        getByName("release") {
            isMinifyEnabled = false
            signingConfigs.findByName("orca")?.let { signingConfig = it }
        }
    }
    flavorDimensions += "abi"
    productFlavors {
        create("arm64") { dimension = "abi"; ndk { abiFilters += "arm64-v8a" }; versionCode = baseVersionCode + 1 }
        create("x86") { dimension = "abi"; ndk { abiFilters += "x86_64" }; versionCode = baseVersionCode + 2 }
        create("all") { dimension = "abi"; ndk { abiFilters += listOf("arm64-v8a", "x86_64") }; versionCode = baseVersionCode + 3 }
    }
    sourceSets {
        getByName("main") { jniLibs.directories += File(staging, "jni").path; assets.directories += File(staging, if (play) "assets-play" else "assets").path }
        // the ABI's Python extension modules (build-mobile.sh)
        getByName("x86") { assets.directories += File(staging, "assets-x86_64").path }
        getByName("arm64") { assets.directories += File(staging, "assets-arm64-v8a").path }
        getByName("all") { assets.directories += listOf(File(staging, "assets-arm64-v8a").path, File(staging, "assets-x86_64").path) }
    }
    if (play) assetPacks += ":data"
    buildFeatures { compose = true; buildConfig = true }
    packaging { jniLibs { useLegacyPackaging = true } }
    androidResources { noCompress += listOf("zip") }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}

kotlin { compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 } }

// ---- the Rust library beside the new screens (lookkit), for both processor types ----
val lookkit = tasks.register("lookkit") {
    val src = rootDir.resolve("../lookkit"); val out = layout.buildDirectory.dir("lookkit").get().asFile
    val ndk = System.getenv("NDK") ?: "${System.getenv("ANDROID_HOME") ?: "${System.getProperty("user.home")}/Android/Sdk"}/ndk/28.2.13676358"
    val home = System.getProperty("user.home")
    inputs.files(fileTree(src.resolve("src")), src.resolve("Cargo.toml"), src.resolve("Cargo.lock")); outputs.dir(out)
    doLast {
        for ((abi, t) in listOf("arm64-v8a" to "aarch64-linux-android", "x86_64" to "x86_64-linux-android")) {
            val p = ProcessBuilder("$home/.cargo/bin/cargo", "build", "--release", "--lib", "--no-default-features", "--locked", "-q", "-j4", "--target", t).directory(src).redirectErrorStream(true)
            p.environment()["CARGO_TARGET_${t.uppercase().replace('-', '_')}_LINKER"] = "$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/${t}28-clang"
            // no paths of this computer inside, and pages of 16 KB as Google Play wants them
            p.environment()["RUSTFLAGS"] = "--remap-path-prefix=$home=~ -C link-arg=-Wl,-z,max-page-size=16384"
            val run = p.start(); val said = run.inputStream.bufferedReader().readText()
            check(run.waitFor() == 0) { "lookkit for $abi:\n$said" }
            src.resolve("target/$t/release/liblookkit.so").copyTo(out.resolve("$abi/liblookkit.so"), overwrite = true)
        }
    }
}
android.sourceSets.getByName("main").jniLibs.directories += layout.buildDirectory.dir("lookkit").get().asFile.path
tasks.named("preBuild") { dependsOn(lookkit) }

dependencies {
    implementation(project(":ui"))
    implementation(platform("androidx.compose:compose-bom:2026.09.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.core:core-ktx:1.18.0")
    implementation("com.caverock:androidsvg-aar:1.4")
    implementation("androidx.webkit:webkit:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
}
