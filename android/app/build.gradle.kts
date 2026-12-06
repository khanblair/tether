plugins {
    id("tether.android.application")
    id("tether.compose")
    id("tether.rust-core")
}

// The app version is the core version: one number in core/Cargo.toml, read here.
val coreVersion: String =
    rootProject
        .file("../core/Cargo.toml")
        .readLines()
        .firstNotNullOf {
            Regex(
                """^version\s*=\s*"(\d+\.\d+\.\d+)"""",
            ).find(it)?.groupValues?.get(1)
        }
val (major, minor, patch) = coreVersion.split(".").map { it.toInt() }

// The client ID of the GitHub OAuth app behind Sign in with GitHub (the device flow). It is public,
// not a secret. With no value the app says sign-in with GitHub is not set up and offers a token.
val githubClientId: String = System.getenv("TETHER_GITHUB_CLIENT_ID").orEmpty().trim()
require(Regex("[A-Za-z0-9._-]{0,64}").matches(githubClientId)) {
    "TETHER_GITHUB_CLIENT_ID may hold only letters, digits, dot, dash, and underscore"
}

// The Google Workspace sign-in uses an OAuth client of type "TVs and Limited Input devices"
// (docs/specs/google-workspace.md section 3). Its id and secret come from the Gradle properties
// tether.google.clientId and tether.google.clientSecret, or from the environment variables
// TETHER_GOOGLE_CLIENT_ID and TETHER_GOOGLE_CLIENT_SECRET in CI. The secret of this client type is
// not confidential, but it is never committed. With no value the app says Google is not available.
fun googleSetting(
    property: String,
    environment: String,
): String =
    providers
        .gradleProperty(property)
        .orElse(providers.environmentVariable(environment))
        .orElse("")
        .get()
        .trim()

val googleClientId: String = googleSetting("tether.google.clientId", "TETHER_GOOGLE_CLIENT_ID")
val googleClientSecret: String =
    googleSetting("tether.google.clientSecret", "TETHER_GOOGLE_CLIENT_SECRET")
require(
    Regex("[A-Za-z0-9._-]{0,128}").matches(googleClientId) &&
        Regex("[A-Za-z0-9._-]{0,128}").matches(googleClientSecret),
) {
    "The Google client id and secret may hold only letters, digits, dot, dash, and underscore"
}

android {
    namespace = "app.tether"

    defaultConfig {
        applicationId = "io.github.khanblair.tether"
        // MAJOR * 1_000_000 + MINOR * 10_000 + PATCH * 100 + ABI, where ABI is 0 for a universal APK.
        versionCode = major * 1_000_000 + minor * 10_000 + patch * 100
        versionName = coreVersion
        resValue("string", "github_oauth_client_id", githubClientId)
        resValue("string", "google_oauth_client_id", googleClientId)
        resValue("string", "google_oauth_client_secret", googleClientSecret)
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    buildFeatures {
        // The GitHub and Google client values are added as generated string resources (see above).
        resValues = true
    }

    flavorDimensions += "distribution"
    productFlavors {
        // Google Play build. Linux mode ships here only if Play policy allows it (open question Q1).
        create("play") {
            dimension = "distribution"
        }
        // GitHub Releases build with every feature. Installs next to the Play build.
        create("full") {
            dimension = "distribution"
            applicationIdSuffix = ".full"
        }
    }

    packaging {
        jniLibs {
            // Linux mode runs libproot.so from nativeLibraryDir, the only place Android lets an app
            // execute a file from, so the libraries must be extracted at install time. AGP refuses
            // extractNativeLibs in a manifest, and its variant API (JniLibsPackaging) has only
            // excludes, pickFirsts, and keepDebugSymbols, so there is no per-flavor switch
            // (docs/specs/linux-spike.md section 5). The default stays true for both flavors.
            // The play flavor has no PRoot. A Play bundle built with
            // -Ptether.legacyJniPackaging=false keeps the libraries uncompressed in the bundle and
            // maps them in place, which saves about 12.7 MB on disk per arm64 phone (P12-05). Do
            // not use it for the full flavor, and check it on a device before the release uses it.
            useLegacyPackaging =
                providers
                    .gradleProperty("tether.legacyJniPackaging")
                    .map(String::toBoolean)
                    .getOrElse(true)
        }
    }

    signingConfigs {
        // Release signing reads the environment; see docs/development.md section 5.
        val keystorePath = System.getenv("TETHER_KEYSTORE_PATH")
        if (!keystorePath.isNullOrBlank()) {
            create("release") {
                storeFile = file(keystorePath)
                storePassword = System.getenv("TETHER_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("TETHER_KEY_ALIAS")
                keyPassword = System.getenv("TETHER_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
            signingConfig = signingConfigs.findByName("release")
        }
    }
}

// A local run can narrow the ABIs with tether.abis (see TetherAbis.kt). The filter above stays
// literal because Android lint checks it for x86_64 support, so the other ABIs are dropped here.
androidComponents {
    onVariants { variant ->
        val kept = tetherAbis(providers)
        DEFAULT_ABIS.filterNot { it in kept }.forEach { abi ->
            variant.packaging.jniLibs.excludes
                .add("**/$abi/*.so")
        }
    }
}

dependencies {
    implementation(project(":core-bridge"))
    implementation(project(":designsystem"))

    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.coroutines.android)

    testImplementation(libs.junit)
    testImplementation(libs.coroutines.test)
    testImplementation(libs.org.json)

    androidTestImplementation(libs.androidx.test.ext.junit)
    androidTestImplementation(libs.androidx.test.runner)
}
