//! Inherit Windows Terminal or the calling console, including redirected handles.
//! Parsing and re-quoting /C would change pipes, percent expansion and nested quotes.
#[cfg(any(windows, test))]
fn tail(line: &[u16]) -> &[u16] {
    let mut quoted = false;
    for (i, &unit) in line.iter().enumerate() {
        match unit {
            34 => quoted = !quoted,
            9 | 32 if !quoted => return &line[i + 1..],
            _ => {}
        }
    }
    &[]
}

#[cfg(windows)]
fn run() -> std::io::Result<i32> {
    use std::{
        ffi::OsString,
        os::windows::{ffi::OsStringExt, process::CommandExt},
        path::PathBuf,
        process::Command,
    };
    use windows_sys::Win32::System::{
        Console::*, Environment::GetCommandLineW, SystemInformation::GetSystemDirectoryW,
    };
    // The command processor handles Ctrl+C. Keep its parent alive to return its exit code.
    unsafe extern "system" fn control(event: u32) -> i32 {
        i32::from(matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT))
    }
    let mut dir = [0u16; 32768];
    let n = unsafe { GetSystemDirectoryW(dir.as_mut_ptr(), dir.len() as u32) } as usize;
    if n == 0 || n >= dir.len() {
        return Err(std::io::Error::last_os_error());
    }
    let exe = PathBuf::from(OsString::from_wide(&dir[..n])).join("cmd.exe");
    // GetCommandLineW is process-owned and NUL-terminated for the process lifetime.
    let args = unsafe {
        let ptr = GetCommandLineW();
        let mut len = 0;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        OsString::from_wide(tail(std::slice::from_raw_parts(ptr, len)))
    };
    let mut command = Command::new(&exe);
    command.env("ComSpec", &exe);
    if !args.is_empty() {
        command.raw_arg(args);
    }
    unsafe {
        SetConsoleCtrlHandler(Some(control), 1);
    }
    Ok(command.status()?.code().unwrap_or(1))
}
#[cfg(windows)]
fn main() {
    std::process::exit(run().unwrap_or_else(|e| {
        eprintln!("WiRusto CMD — {e}");
        1
    }))
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Requires Windows 11");
    std::process::exit(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_is_verbatim() {
        for (s, expected) in [
            (
                r#""C:\Мои файлы\WiRusto CMD.exe" /d /s /c ""a b" | find "x" > out""#,
                r#"/d /s /c ""a b" | find "x" > out""#,
            ),
            ("cmd\t/k echo %PATH%", "/k echo %PATH%"),
            ("cmd", ""),
            ("cmd  /?", " /?"),
        ] {
            assert_eq!(
                tail(&s.encode_utf16().collect::<Vec<_>>()),
                expected.encode_utf16().collect::<Vec<_>>()
            );
        }
    }
}
