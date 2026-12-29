// OrcaSlicer for Android, native UI. The engine (liborcacore.so, from OrcaSlicer's libslic3r) and the generated
// assets are staged by mobile/build-mobile.sh into build/staging/<abi> before Gradle runs.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val appVersion = "0.1.1"
val baseVersionCode = 20   // one code per processor type below
val staging = file("build/staging")
// -Pplay: the bundle for Google Play, both processor types in one file, the profiles and pages in a pack of their own (size limit)
val play = project.hasProperty("play")
// The key and its password come from outside this folder (SLICER_KEYSTORE, SLICER_KEY_PASSWORD)
val keystore = file(System.getenv("SLICER_KEYSTORE") ?: "no-key")
val keyPass = System.getenv("SLICER_KEY_PASSWORD") ?: ""

android {
    namespace = "org.orcaport.mobile"
    compileSdk = 36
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
        getByName("main") { jniLibs.srcDir(File(staging, "jni")); assets.srcDir(File(staging, if (play) "assets-play" else "assets")) }
        // the ABI's Python extension modules (build-mobile.sh)
        getByName("x86") { assets.srcDir(File(staging, "assets-x86_64")) }
        getByName("arm64") { assets.srcDir(File(staging, "assets-arm64-v8a")) }
        getByName("all") { assets.srcDirs(File(staging, "assets-arm64-v8a"), File(staging, "assets-x86_64")) }
    }
    if (play) assetPacks += ":data"
    buildFeatures { compose = true; buildConfig = true }
    packaging { jniLibs { useLegacyPackaging = true } }
    androidResources { noCompress += listOf("zip") }
    composeOptions { kotlinCompilerExtensionVersion = "1.5.14" }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    kotlinOptions { jvmTarget = "17" }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2024.09.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.9.2")
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("com.caverock:androidsvg-aar:1.4")
    implementation("androidx.webkit:webkit:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.8.1")
}
