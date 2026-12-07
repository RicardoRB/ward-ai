plugins { `java-library` }
dependencyLocking { lockAllConfigurations() }
dependencies {
    api("org.jspecify:jspecify:1.0.1")
    annotationProcessor("org.example:processor:1.0.0")
    testImplementation("org.example:test-support:2.0.0")
}
