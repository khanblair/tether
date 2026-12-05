plugins {
    id("tether.android.library")
    id("tether.compose")
    id("tether.screenshots")
}

android {
    namespace = "app.tether.design"

    testOptions.unitTests.isIncludeAndroidResources = true
}

dependencies {
    implementation(libs.compose.animation.core)

    debugImplementation(libs.compose.ui.test.manifest)

    testImplementation(libs.junit)
    testImplementation(libs.compose.ui.test.junit4)
    testImplementation(libs.robolectric)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.compose)
}
