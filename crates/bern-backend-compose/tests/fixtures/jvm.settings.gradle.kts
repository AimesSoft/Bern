// Shared runners can lose access to the primary Maven Central endpoint.
// Keep the mirror scoped to the two JVM test projects.
pluginManagement {
    repositories {
        if (System.getenv("GITHUB_ACTIONS") == "true") {
            maven("https://maven-central.storage-download.googleapis.com/maven2/")
        }
        mavenCentral()
    }
}
dependencyResolutionManagement {
    repositories {
        if (System.getenv("GITHUB_ACTIONS") == "true") {
            maven("https://maven-central.storage-download.googleapis.com/maven2/")
        }
        mavenCentral()
    }
}
rootProject.name = rootDir.name.removeSuffix("-compose")
