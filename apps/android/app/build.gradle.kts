plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.universalsim.extender"
    compileSdk = 36

    defaultConfig {
        // The store id. `namespace` above keeps the old name: the JNI symbols in
        // crates/android-jni are built from it.
        applicationId = "uk.co.unisim.screens"
        minSdk = 24
        targetSdk = 36
        versionCode = 10001
        versionName = "1.0"
    }

    // Release signing comes only from the environment, so no key is ever in the
    // repo. Play takes the suite's upload key (universal-pdf-upload.jks). The
    // `if`s matter: a signingConfig with no storeFile fails the build.
    val keystorePath: String? = System.getenv("ANDROID_KEYSTORE_PATH")
    signingConfigs {
        if (keystorePath != null) create("release") {
            storeFile = file(keystorePath)
            storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("ANDROID_KEY_ALIAS")
            keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = false
            if (keystorePath != null) signingConfig = signingConfigs.getByName("release")
        }
    }

    buildFeatures { compose = true }
    composeOptions { kotlinCompilerExtensionVersion = "1.5.14" }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }

    // libextender_mobile.so per ABI is dropped into src/main/jniLibs by cargo-ndk
    // (see ../README.md).

    // The knowledge base's articles are the browser client's files, packed as
    // assets rather than copied: one set of articles for every client. They
    // land at the assets root as en.md, fr.md, … — see Knowledge.kt.
    sourceSets["main"].assets.srcDir("../../web/knowledge")
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2024.06.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.activity:activity-compose:1.9.0")
    implementation("androidx.core:core-ktx:1.13.1")
    // QR scanning of the host's connection code.
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    // WebSocket client for the "cast to a browser" rendezvous (RoomSession): the
    // app joins a receiver tab's room over wss:// and sends control frames.
    implementation("com.squareup.okhttp3:okhttp:4.12.0")

    // Unit tests (src/test, `./gradlew testDebugUnitTest`): the saved-computers
    // file parser. org.json here is the real library — android.jar's copy is
    // only stubs off a device, and SavedFile.kt reads and writes with it.
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
