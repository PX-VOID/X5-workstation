plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "dev.x5.app"
    compileSdk = 35

    defaultConfig {
        applicationId = "dev.x5.app"
        minSdk = 26
        targetSdk = 35
        versionCode = 11
        versionName = "0.10.0-phase10"

        // ARM64 only.
        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    signingConfigs {
        // Releases are signed with the local Android debug key when present.
        // Replace with a private release keystore outside the repo for store distribution.
        val debugKey = File(System.getProperty("user.home"), ".android/debug.keystore")
        if (debugKey.isFile) {
            create("release") {
                storeFile = debugKey
                storePassword = "android"
                keyAlias = "androiddebugkey"
                keyPassword = "android"
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            signingConfigs.findByName("release")?.let { signingConfig = it }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    packaging {
        jniLibs {
            // Keep native tools as real files so the shell can start them.
            useLegacyPackaging = true
        }
    }
}

// No AndroidX or third-party dependencies on purpose: keep the base small.
