pluginManagement {
    includeBuild("build-logic")
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
        // The Kotlin half of rustls-platform-verifier (git over HTTPS on Android). The rustls
        // project publishes it only here. The filter limits this repository to that one group.
        maven {
            url = uri("https://github.com/rustls/rustls-platform-verifier/raw/maven-archive/android-release-support/maven/")
            content { includeGroup("org.rustls") }
        }
    }
}

rootProject.name = "tether"

include(":app")
include(":core-bridge")
include(":designsystem")

// Proof that detekt fails on a long function. Built only by tools/check-smell-fixtures.sh.
if (providers.gradleProperty("tether.smellFixtures").orNull == "true") include(":smell-fixtures")
