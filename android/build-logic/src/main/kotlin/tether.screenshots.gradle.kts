plugins {
    id("io.github.takahirom.roborazzi")
}

// Reference images for the screenshot tests. `just screenshots-record` rewrites them.
roborazzi {
    outputDir.set(layout.projectDirectory.dir("src/test/screenshots"))
}
