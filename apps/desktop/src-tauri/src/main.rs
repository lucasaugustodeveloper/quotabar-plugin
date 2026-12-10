fn main() {
    // Work around the WebKitGTK DMA-BUF/GBM failure reported by Linux users.
    // Set this before Tauri creates any threads or webviews. Users can opt back
    // into the default renderer by launching with WEBKIT_DISABLE_DMABUF_RENDERER=0.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // Rust 2024 makes process environment mutation unsafe; this runs first in main.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }

    quotabar_desktop_lib::run();
}
