//! How this app starts console programs (`setu-daemon`, `adb`), and how it stops
//! a daemon that an earlier run of the app left behind.

use std::path::Path;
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

/// Whether this user may stop process `pid` and it runs `program`.
///
/// Only the file name is compared: an update can move or replace the program
/// while an older copy still runs. A pid alone proves nothing, because the
/// system hands it to another process once the first one ends.
pub fn can_stop_program(pid: u32, program: &Path) -> bool {
    process(pid, program, false)
}

/// Stop process `pid` if it still runs `program`. Returns whether the stop was
/// delivered; the caller waits for the process to go away.
pub fn stop_program(pid: u32, program: &Path) -> bool {
    process(pid, program, true)
}

/// Windows file names ignore case; elsewhere they don't.
#[cfg(any(windows, target_os = "linux"))]
fn same_program(image: &Path, program: &Path) -> bool {
    let (Some(image), Some(program)) = (image.file_name(), program.file_name()) else {
        return false;
    };
    if cfg!(windows) {
        image.eq_ignore_ascii_case(program)
    } else {
        image == program
    }
}

#[cfg(target_os = "linux")]
fn process(pid: u32, program: &Path, stop: bool) -> bool {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    // 0 and negative values address process groups.
    let Some(target) = i32::try_from(pid).ok().filter(|pid| *pid > 0) else {
        return false;
    };
    let Ok(image) = std::fs::read_link(format!("/proc/{pid}/exe")) else {
        return false;
    };
    // Linux marks a program whose file was replaced by an update.
    let image = image.as_os_str().as_bytes();
    let image = image.strip_suffix(b" (deleted)").unwrap_or(image);
    if !same_program(Path::new(OsStr::from_bytes(image)), program) {
        return false;
    }
    let signal = if stop { libc::SIGKILL } else { 0 };
    // SAFETY: `kill` takes two integers and touches no memory of ours.
    unsafe { libc::kill(target, signal) == 0 }
}

#[cfg(windows)]
fn process(pid: u32, program: &Path, stop: bool) -> bool {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };

    // SAFETY: the handle is checked, used only while open, and closed once.
    // The buffer outlives the call and `length` holds its size. The open handle
    // also keeps the pid from being reused between the check and the stop.
    unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
            0,
            pid,
        );
        if handle.is_null() {
            return false;
        }
        let mut buffer = vec![0u16; 32_768];
        let mut length = buffer.len() as u32;
        let named = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut length,
        ) != 0;
        let image = PathBuf::from(OsString::from_wide(&buffer[..length as usize]));
        let matches = named && same_program(&image, program);
        let done = matches && (!stop || TerminateProcess(handle, 1) != 0);
        CloseHandle(handle);
        done
    }
}

/// Setu doesn't ship for other systems, so a leftover daemon is left alone.
#[cfg(not(any(windows, target_os = "linux")))]
fn process(_pid: u32, _program: &Path, _stop: bool) -> bool {
    false
}

#[cfg(all(test, any(windows, target_os = "linux")))]
mod tests {
    use super::*;

    #[test]
    fn only_the_named_program_can_be_stopped() {
        let me = std::process::id();
        let program = std::env::current_exe().expect("test program");
        assert!(can_stop_program(me, &program));
        assert!(!can_stop_program(me, Path::new("setu-daemon")));
        assert!(!stop_program(me, Path::new("setu-daemon")));
        assert!(!can_stop_program(0, &program));
        assert!(!can_stop_program(u32::MAX, &program));
    }
}
