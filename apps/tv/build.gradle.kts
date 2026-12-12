import java.net.URI
import java.security.MessageDigest

// spec: docs/architecture/platforms.md#tv-home-surface
plugins {
    id("com.android.application") version "9.1.0"
}

android {
    namespace = "os.yaai.tv"
    packaging { jniLibs.useLegacyPackaging = true }
    compileSdk = 36
    defaultConfig {
        minSdk = 30
        ndk { abiFilters += "armeabi-v7a" }
        targetSdk = 35
        versionCode = 1
        versionName = "0.1"
    }
    sourceSets["main"].jniLibs.srcDir("build/native")
    sourceSets["main"].res.srcDir("build/extractor")
}

// Package exactly the Rust build for the 32-bit Shield, including native TLS dependencies.
val rust = tasks.register<Exec>("buildRust") {
    val sdk = androidComponents.sdkComponents.sdkDirectory.get().asFile
    val ndk = sdk.resolve("ndk/27.2.12479018")
    val host = if (System.getProperty("os.name").startsWith("Mac")) "darwin" else "linux"
    val tools = ndk.resolve("toolchains/llvm/prebuilt/$host-x86_64/bin")
    val compiler = tools.resolve("armv7a-linux-androideabi30-clang")
    environment("ANDROID_NDK_HOME", ndk)
    environment("PATH", "$tools:${System.getenv("PATH")}")
    environment("CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER", compiler)
    environment("CC_armv7_linux_androideabi", compiler)
    environment("AR_armv7_linux_androideabi", tools.resolve("llvm-ar"))
    commandLine("cargo", "build", "--locked", "--release", "--target", "armv7-linux-androideabi", "-p", "yaai-tv")
}

val stageRust = tasks.register<Copy>("stageRust") {
    dependsOn(rust)
    from("../../target/armv7-linux-androideabi/release/libyaai_tv.so")
    into(layout.buildDirectory.dir("native/armeabi-v7a"))
}

tasks.named("preBuild") { dependsOn(stageRust) }

dependencies {
    testImplementation("junit:junit:4.13.2")
    implementation("androidx.media3:media3-exoplayer:1.11.1")
    implementation("androidx.media3:media3-ui:1.11.1")
    implementation("androidx.media3:media3-datasource-okhttp:1.11.1")
    implementation("androidx.media3:media3-exoplayer-hls:1.11.1")
    implementation("androidx.media3:media3-exoplayer-dash:1.11.1")
    implementation("io.github.junkfood02.youtubedl-android:library:0.18.1")
}

// spec: docs/architecture/platforms.md#android-extraction
val extractor = tasks.register("packageExtractor") {
    val version = "2026.11.23"
    val digest = "e8665ed64d6b9172773e812f891fb707a0cb1ee8d9ef4fc1acb00cabee4c5256"
    val destination = layout.buildDirectory.file("extractor/raw/ytdlp")
    inputs.property("version", version)
    inputs.property("sha256", digest)
    outputs.file(destination)
    doLast {
        val source = URI("https://github.com/yt-dlp/yt-dlp/releases/download/$version/yt-dlp")
        val bytes = source.toURL().openStream().use { it.readBytes() }
        val hash = MessageDigest.getInstance("SHA-256").digest(bytes)
        check(hash.joinToString("") { "%02x".format(it) } == digest)
        destination.get().asFile.apply {
            parentFile.mkdirs()
            writeBytes(bytes)
        }
    }
}
tasks.named("preBuild") { dependsOn(extractor) }
