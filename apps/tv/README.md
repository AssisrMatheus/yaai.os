# yaai.os on Android TV

Build on Linux or macOS with Gradle 9.4.1, Android SDK 36, build tools 36, NDK 27.2.12479018 and the pinned Rust toolchain.
Set ANDROID_HOME to the SDK root and install the Rust target with `rustup target add armv7-linux-androideabi`.
From the repository root run `gradle -p apps/tv assembleDebug`. The APK under `apps/tv/build/outputs/apk/debug/`
includes the Rust library for the 32-bit Shield.

Install with `adb install -r apps/tv/build/outputs/apk/debug/*.apk`. Open `os.yaai.tv/.HomeActivity` before selecting it
as Home. Keep your current launcher installed and enabled. Record its component before installing with
`adb shell cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME`.

To undo a Home change, run `adb shell cmd package set-home-activity PACKAGE/ACTIVITY` with that original component.
