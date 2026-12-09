//! 读取当前 Windows 桌面壁纸，缩成适合做歌词背景的 JPEG data URL。
//! 只在本地读取和编码，不上传任何图片。

use std::sync::OnceLock;

static CACHE: OnceLock<Option<String>> = OnceLock::new();

pub fn desktop_wallpaper() -> Option<String> {
    CACHE.get_or_init(read_wallpaper_data_url).clone()
}

#[cfg(windows)]
fn read_wallpaper_data_url() -> Option<String> {
    use base64::Engine;
    use std::path::PathBuf;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let mut candidates: Vec<PathBuf> = Vec::new();

    // 当前实际生效的壁纸（含幻灯片/主题转码后的版本）
    if let Ok(appdata) = std::env::var("APPDATA") {
        candidates.push(
            PathBuf::from(appdata)
                .join("Microsoft")
                .join("Windows")
                .join("Themes")
                .join("TranscodedWallpaper"),
        );
    }

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey("Control Panel\\Desktop") {
        if let Ok(path) = key.get_value::<String, _>("WallPaper") {
            if !path.trim().is_empty() {
                candidates.push(PathBuf::from(path));
            }
        }
    }

    // 幻灯片模式下最近使用过的壁纸
    if let Ok(key) =
        hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Wallpapers")
    {
        for name in [
            "BackgroundHistoryPath0",
            "BackgroundHistoryPath1",
            "BackgroundHistoryPath2",
            "BackgroundHistoryPath3",
        ] {
            if let Ok(path) = key.get_value::<String, _>(name) {
                if !path.trim().is_empty() {
                    candidates.push(PathBuf::from(path));
                }
            }
        }
    }

    candidates.sort();
    candidates.dedup();

    for path in candidates {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(image) = image::load_from_memory(&bytes) else {
            continue;
        };
        let mut rgb = image.to_rgb8();
        let (w, h) = rgb.dimensions();
        // 背景最终会模糊，1920 以内足够，避免把几 MB 的原图塞进 IPC。
        if w > 1920 || h > 1200 {
            rgb = image::imageops::thumbnail(&rgb, 1920, 1200);
        }

        let mut out = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82);
        if encoder.encode_image(&rgb).is_err() {
            continue;
        }
        let b64 = base64::engine::general_purpose::STANDARD.encode(out);
        return Some(format!("data:image/jpeg;base64,{b64}"));
    }

    None
}

#[cfg(not(windows))]
fn read_wallpaper_data_url() -> Option<String> {
    None
}
