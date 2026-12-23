//! Shared by the fake executables: report whether this process has a console
//! window, so a test can prove how it was started (BF-03).

/// When `FAKE_CONSOLE_FILE` is set, write `window` or `none` to that path.
pub fn record_console_window() {
    #[cfg(windows)]
    if let Some(path) = std::env::var_os("FAKE_CONSOLE_FILE") {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetConsoleWindow() -> *mut std::ffi::c_void;
        }
        // SAFETY: takes no arguments and only reads this process's console.
        let window = unsafe { GetConsoleWindow() };
        let text = if window.is_null() { "none" } else { "window" };
        let _ = std::fs::write(path, text);
    }
}
