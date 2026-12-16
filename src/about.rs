use std::ptr::{null, null_mut};
use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

type Link = (&'static str, &'static str);

// The editor displays these links and may only open exact entries in this list.
pub const CREDITS: &[(&str, &[Link])] = &[
    (
        "IDPhoto",
        &[
            ("www.codexni.com", env!("CARGO_PKG_HOMEPAGE")),
            ("Licencia MIT", "https://opensource.org/license/mit"),
        ],
    ),
    (
        "Rostros",
        &[
            ("SeetaFace", "https://github.com/seetaface/SeetaFaceEngine"),
            ("RustFace", "https://github.com/atomashpolskiy/rustface"),
        ],
    ),
    (
        "Imágenes",
        &[
            ("image", "https://github.com/image-rs/image"),
            (
                "fast_image_resize",
                "https://github.com/cykooz/fast_image_resize",
            ),
        ],
    ),
    (
        "Compresión",
        &[
            ("MozJPEG", "https://github.com/mozilla/mozjpeg"),
            ("mozjpeg-rust", "https://github.com/ImageOptim/mozjpeg-rust"),
            ("mozjpeg-sys", "https://github.com/kornelski/mozjpeg-sys"),
        ],
    ),
    (
        "Interfaz",
        &[
            ("Tao", "https://github.com/tauri-apps/tao"),
            ("Wry", "https://github.com/tauri-apps/wry"),
            ("WebView2-rs", "https://github.com/wravery/webview2-rs"),
            ("RFD", "https://github.com/PolyMeilex/rfd"),
            ("Lucide", "https://github.com/lucide-icons/lucide"),
        ],
    ),
    (
        "Datos",
        &[
            ("Serde", "https://github.com/serde-rs/serde"),
            ("serde_json", "https://github.com/serde-rs/json"),
            ("Base64", "https://github.com/marshallpierce/rust-base64"),
        ],
    ),
    (
        "Desarrollo",
        &[
            ("Rust", "https://github.com/rust-lang/rust"),
            ("anyhow", "https://github.com/dtolnay/anyhow"),
            ("winresource", "https://github.com/BenjaminRi/winresource"),
            ("windows-rs", "https://github.com/microsoft/windows-rs"),
        ],
    ),
];

fn allowed(url: &str) -> bool {
    CREDITS
        .iter()
        .any(|(_, links)| links.iter().any(|(_, href)| *href == url))
}

pub fn open(url: &str) -> bool {
    if !allowed(url) {
        return false;
    }
    let wide: Vec<_> = url.encode_utf16().chain([0]).collect();
    // SAFETY: wide is NUL-terminated and alive for the duration of ShellExecuteW.
    // The default verb opens this HTTPS URL in the user's browser.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            wide.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    result as isize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_credit_links_are_allowed() {
        for (_, links) in CREDITS {
            for (_, link) in *links {
                assert!(link.starts_with("https://") && allowed(link));
            }
        }
        assert!(!allowed("https://www.codexni.com/other"));
        assert!(!allowed("file:///C:/"));
        assert!(!allowed("https://github.com/"));
    }
}
