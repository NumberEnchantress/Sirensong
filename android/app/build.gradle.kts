plugins {
    id("com.android.application")
}

android {
    // A placeholder: the id is permanent once an APK is shared, so it waits
    // for the maintainer's choice.
    namespace = "io.github.numberenchantress.sirensong"
    compileSdk = 36
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "io.github.numberenchantress.sirensong"
        // Android 14 or newer.
        minSdk = 34
        targetSdk = 36
        // A release passes its own, from the tag: -PsirensongVersionCode=111009
        // -PsirensongVersionName=0.111.0. Local builds keep these.
        versionCode =
            providers.gradleProperty("sirensongVersionCode").orNull?.toInt() ?: 103
        versionName =
            providers.gradleProperty("sirensongVersionName").orNull ?: "0.17.3-mod103"
    }

    buildTypes {
        release {
            // Signed with the building machine's debug key until there is a
            // release key, so the APK installs as it is. An update has to
            // carry the same key: with another one, Android asks for the app
            // to be uninstalled first, which signs it out. A published
            // release builds unsigned (-PsirensongUnsigned) and is signed
            // afterwards with the release key.
            signingConfig =
                if (providers.gradleProperty("sirensongUnsigned").isPresent) {
                    null
                } else {
                    signingConfigs.getByName("debug")
                }
            // Nothing about the checkout it was built from.
            vcsInfo.include = false
        }
    }

    // The list of dependencies Gradle encrypts for Google Play: not used.
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }

    // One APK per ABI: x86_64 for the emulator, arm64-v8a for phones.
    splits {
        abi {
            isEnable = true
            reset()
            include("x86_64", "arm64-v8a")
            isUniversalApk = false
        }
    }
}
