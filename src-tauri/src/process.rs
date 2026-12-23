//! How this app starts console programs (`setu-daemon`, `adb`).

use std::process::Command;

/// Win32 `CREATE_NO_WINDOW`.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Keep a console child from opening its own window (BF-03).
///
/// The release app is a GUI program with no console to share, so Windows gives
/// a console child a new visible one, and closing that window kills the child.
/// `DETACHED_PROCESS` would not do: the daemon runs `adb` itself, and a child
/// of a process with no console at all gets a visible one again.
pub fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}
