import groovy.json.JsonSlurper
import java.util.Properties
import java.util.zip.ZipFile

// spec: docs/architecture/platforms.md#tv-home-surface
plugins {
    id("com.android.application") version "9.1.0"
}

android {
    buildFeatures { resValues = true }
    // spec: docs/specs/twitch.spec.md#device-authorization
    namespace = "os.yaai.tv"
    compileSdk = 36
    buildTypes {
        create("household") {
            initWith(getByName("release"))
            isDebuggable = false
            signingConfig = signingConfigs.getByName("debug")
        }
    }
    defaultConfig {
        val local = rootProject.file("local.properties")
        val installation = Properties()
        if (local.isFile) local.inputStream().use { installation.load(it) }
        val twitchId = providers.gradleProperty("twitchClientId").orNull ?: installation.getProperty("twitchClientId", "")
        require(twitchId.matches(Regex("[a-zA-Z0-9]{0,128}")))
        if (providers.gradleProperty("tvPublication").isPresent) {
            require(twitchId.isNotBlank()) { "Configure twitchClientId before publishing TV" }
        }
        resValue("string", "twitch_client_id", twitchId)
        minSdk = 30
        testInstrumentationRunner = "os.yaai.tv.DialogueCheck"
        ndk { abiFilters += listOf("armeabi-v7a", "arm64-v8a") }
        targetSdk = 35
        // spec: docs/repo/ci.md#tv-releases
        val version = (JsonSlurper().parse(file("package.json")) as Map<*, *>)["version"] as String
        val parts = version.split(".").map(String::toInt)
        require(parts.size == 3 && parts[0] in 0..2099 && parts.drop(1).all { it in 0..999 })
        versionCode = parts[0] * 1_000_000 + parts[1] * 1_000 + parts[2]
        versionName = version
    }
    // spec: docs/specs/youtube-source.spec.md#device-authorization
    val registration = file(System.getProperty("user.home") + "/.config/yaai.os/tv-signing/youtube")
    if (registration.exists() && !providers.gradleProperty("tvPublication").isPresent) {
        val client = registration.resolve("tv-client.json")
        require(registration.listFiles()?.singleOrNull() == client && client.isFile && client.length() in 1..4096)
        val fields = JsonSlurper().parse(client) as Map<*, *>
        require(fields.keys == setOf("clientId", "clientSecret") && fields.values.all { it is String && it.isNotBlank() })
        sourceSets["household"].assets.srcDir(registration)
        if (providers.gradleProperty("privateTvTest").isPresent) sourceSets["debug"].assets.srcDir(registration)
    }
    sourceSets["household"].kotlin.srcDir("src/release/kotlin")
    sourceSets["main"].res.srcDirs("build/generated/tvResources", "build/generated/visionRoles")
    sourceSets["main"].assets.srcDir("build/generated/phone")
    sourceSets["main"].jniLibs.srcDir("build/native")
}

// Build for the 32-bit Shield and 64-bit Android projectors, including native TLS dependencies.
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
    val arm64 = tools.resolve("aarch64-linux-android30-clang")
    environment("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER", arm64)
    environment("CC_aarch64_linux_android", arm64)
    environment("AR_aarch64_linux_android", tools.resolve("llvm-ar"))
    commandLine("cargo", "build", "--locked", "--release", "--target", "armv7-linux-androideabi",
        "--target", "aarch64-linux-android", "-p", "yaai-tv")
}

val stageRust = tasks.register<Copy>("stageRust") {
    dependsOn(rust)
    from("../../target/armv7-linux-androideabi/release/libyaai_tv.so") { into("armeabi-v7a") }
    from("../../target/aarch64-linux-android/release/libyaai_tv.so") { into("arm64-v8a") }
    into(layout.buildDirectory.dir("native"))
}

// spec: docs/architecture/platforms.md#tv-home-surface
val tvResources = tasks.register<Exec>("tvResources") {
    val output = layout.buildDirectory.dir("generated/tvResources").get().asFile
    inputs.dir("../../packages/i18n")
    inputs.file("../../Cargo.lock")
    outputs.dir(output)
    doFirst { output.deleteRecursively() }
    commandLine("cargo", "run", "--locked", "--quiet", "-p", "yaai-i18n", "--example", "tv_resources", "--", output)
}

// spec: docs/architecture/vision.md#native-roles
val visionRoles = tasks.register<Exec>("visionRoles") {
    val output = layout.buildDirectory.dir("generated/visionRoles").get().asFile
    inputs.dir("../../packages/theme-vision")
    inputs.dir("../../packages/token-kit/src")
    inputs.file("../../Cargo.lock")
    outputs.dir(output)
    commandLine("cargo", "run", "--locked", "--quiet", "-p", "theme-vision", "--example", "android_roles", "--", output)
}

// screen: docs/screens/service-pairing.screen.md#data
val phonePage = tasks.register<Exec>("phonePage") {
    val output = layout.buildDirectory.file("generated/phone/phone.js").get().asFile
    inputs.files("package.json", "src/phone.ts", "../../pnpm-lock.yaml")
    outputs.file(output)
    commandLine("bun", "run", "build:phone")
}

tasks.named("preBuild") { dependsOn(stageRust, tvResources, visionRoles, phonePage) }

dependencies {
    implementation("androidx.core:core:1.8.0")
    implementation("androidx.recyclerview:recyclerview:1.3.0")
    testImplementation("junit:junit:4.13.2")
    implementation("androidx.media3:media3-exoplayer:1.11.1")
    implementation("androidx.media3:media3-ui:1.11.1")
    implementation("androidx.media3:media3-datasource-okhttp:1.11.1")
    implementation("androidx.media3:media3-exoplayer-hls:1.11.1")
    implementation("androidx.media3:media3-exoplayer-dash:1.11.1")
}

// spec: docs/specs/youtube-source.spec.md#device-authorization
val releaseApk = layout.buildDirectory.file("outputs/apk/release/yaai-tv-release-unsigned.apk")
tasks.matching { it.name == "assembleRelease" }.configureEach {
    doLast {
        ZipFile(releaseApk.get().asFile).use { apk ->
            check(apk.getEntry("assets/tv-client.json") == null) {
                "Release APK contains a private YouTube registration"
            }
        }
    }
}
