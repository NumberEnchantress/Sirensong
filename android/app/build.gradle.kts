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
        versionCode = 1
        versionName = "0.17.1"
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
