//! Local QR encoding for every service. No account information goes to an image provider.
//! screen: docs/screens/service-pairing.screen.md

/// One byte per module, including the required four-module white quiet zone.
fn modules(link: &str) -> Option<Vec<u8>> {
    if link.is_empty() || link.len() > 512 {
        return None;
    }
    let qr = qrcodegen::QrCode::encode_text(link, qrcodegen::QrCodeEcc::Medium).ok()?;
    let end = qr.size().checked_add(4)?;
    let mut pixels = Vec::new();
    for y in -4..end {
        for x in -4..end {
            pixels.push(u8::from(qr.get_module(x, y)));
        }
    }
    Some(pixels)
}

/// The Android worker owns the input string and receives a local byte array.
#[cfg(target_os = "android")]
#[expect(unsafe_code, reason = "JNI entry point for the TV pairing surface")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_ServicePairing_modules<'local>(
    mut unowned: jni::EnvUnowned<'local>,
    _host: jni::objects::JObject<'local>,
    link: jni::objects::JString<'local>,
) -> jni::objects::JByteArray<'local> {
    unowned
        .with_env(|env| env.byte_array_from_slice(&modules(&link.to_string()).unwrap_or_default()))
        .resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_links_have_a_quiet_zone_and_bounded_size() {
        for link in [
            "https://youtube.com/qr/activate/ABC-DEF",
            "https://plex.tv/link",
            "https://www.twitch.tv/activate?device-code=ABC",
            "https://media.example/web/#/quickconnect?code=123456",
        ] {
            let pixels = modules(link).unwrap_or_default();
            let side = pixels.len().isqrt();
            assert!(side >= 29);
            assert_eq!(side.checked_mul(side), Some(pixels.len()));
            for row in pixels.chunks_exact(side).take(4) {
                assert!(row.iter().all(|&bit| bit == 0));
            }
            assert!(pixels.contains(&1));
        }
        assert_eq!(modules(&"x".repeat(513)), None);
    }
}
