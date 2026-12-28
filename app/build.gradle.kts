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
        versionCode = 6
        versionName = "0.6.0-phase6"

        // ARM64 only.
        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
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
