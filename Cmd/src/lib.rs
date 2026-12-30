#[cfg(windows)]
#[path = "../../shared/console_style.rs"]
mod console_style;
use std::{
    fs,
    io::{self, BufRead, Write},
    path::PathBuf,
};

fn words(line: &str, ps: bool) -> io::Result<Vec<String>> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut started = false;
    for c in line.chars() {
        if quote == Some(c) {
            quote = None;
        } else if quote.is_some() {
            word.push(c);
        } else if c == '"' || ps && c == '\'' {
            started = true;
            quote = Some(c);
        } else if c.is_whitespace() {
            if started {
                out.push(std::mem::take(&mut word));
                started = false;
            }
        } else {
            if matches!(c, '|' | '<' | '>' | '&' | ';') {
                return Err(io::Error::other(
                    "Operators and pipelines are unavailable in this version",
                ));
            }
            started = true;
            word.push(c);
        }
    }
    if quote.is_some() {
        return Err(io::Error::other("Unclosed quotation mark"));
    }
    if started {
        out.push(word);
    }
    Ok(out)
}

fn main_command(
    args: &[String],
    ps: bool,
    cwd: &mut PathBuf,
    out: &mut impl Write,
) -> io::Result<Option<i32>> {
    let Some(command) = args.first() else {
        return Ok(None);
    };
    let rest = &args[1..];
    let path = |i: usize| -> io::Result<PathBuf> {
        Ok(cwd.join(
            rest.get(i)
                .ok_or_else(|| io::Error::other("Missing path"))?,
        ))
    };
    let command = command.to_ascii_lowercase();
    match command.as_str() {
        "exit" => return Ok(Some(rest.last().and_then(|s| s.parse().ok()).unwrap_or(0))),
        "echo" | "write-output" => writeln!(out, "{}", rest.join(" "))?,
        "pwd" | "get-location" => writeln!(out, "{}", cwd.display())?,
        "cd" | "chdir" | "set-location" => {
            if rest.is_empty() {
                writeln!(out, "{}", cwd.display())?
            } else {
                let dir = path(usize::from(rest[0].eq_ignore_ascii_case("/d")))?;
                if !dir.is_dir() {
                    return Err(io::Error::other("Directory not found"));
                }
                *cwd = dir;
            }
        }
        "dir" | "ls" | "get-childitem" => {
            for entry in fs::read_dir(if rest.is_empty() {
                cwd.clone()
            } else {
                path(0)?
            })? {
                let entry = entry?;
                writeln!(
                    out,
                    "{}{}",
                    entry.file_name().to_string_lossy(),
                    if entry.file_type()?.is_dir() { "/" } else { "" }
                )?;
            }
        }
        "mkdir" | "md" => fs::create_dir_all(path(0)?)?,
        "type" | "cat" | "get-content" => {
            for name in rest {
                io::copy(&mut fs::File::open(cwd.join(name))?, out)?;
            }
        }
        "copy" | "copy-item" => {
            let src = path(0)?;
            let mut dst = path(1)?;
            if dst.is_dir() {
                dst.push(src.file_name().ok_or(io::ErrorKind::InvalidInput)?);
            }
            let mut input = fs::File::open(src)?;
            io::copy(&mut input, &mut fs::File::create_new(dst)?)?;
        }
        "tree" => {
            let mut stack=vec![(if rest.is_empty(){cwd.clone()}else{path(0)?},0usize)];
            while let Some((dir,depth))=stack.pop(){
                writeln!(out,"{}{}","  ".repeat(depth),dir.file_name().unwrap_or(dir.as_os_str()).to_string_lossy())?;
                let mut children=Vec::new();
                for entry in fs::read_dir(dir)?{
                    let entry=entry?;
                    if entry.file_type()?.is_dir() {
                        #[cfg(windows)]
                        {
                            use std::os::windows::fs::MetadataExt;
                            if entry.metadata()?.file_attributes()&0x400!=0{continue;}
                        }
                        children.push(entry.path());
                    }
                }
                children.sort_unstable_by(|a,b|b.cmp(a));
                stack.extend(children.into_iter().map(|p|(p,depth+1)));
            }
        }
        "fc" => {
            let mut a=io::BufReader::new(fs::File::open(path(0)?)?);
            let mut b=io::BufReader::new(fs::File::open(path(1)?)?);
            loop {
                let left=a.fill_buf()?;
                let right=b.fill_buf()?;
                let n=left.len().min(right.len());
                if left[..n]!=right[..n] || n==0&&left.len()!=right.len(){
                    writeln!(out,"Files differ")?;return Ok(Some(1));
                }
                if n==0{break}
                a.consume(n);b.consume(n);
            }
            writeln!(out,"Files match")?;
        }
        "findstr" => {
            let from=usize::from(rest.first().is_some_and(|s|s.eq_ignore_ascii_case("/l")));
            let pattern=rest.get(from).ok_or_else(||io::Error::other("Missing literal pattern"))?;
            let mut found=false;
            for name in &rest[from+1..]{
                for line in io::BufReader::new(fs::File::open(cwd.join(name))?).lines(){
                    let line=line?;
                    if line.contains(pattern){writeln!(out,"{line}")?;found=true;}
                }
            }
            if !found{return Ok(Some(1))}
        }
        "hostname" => writeln!(out, "{}", machine_name()?)?,
        "whoami" => writeln!(out, "{}", user_name()?)?,
        "where" | "where.exe" => {
            let name = rest
                .first()
                .ok_or_else(|| io::Error::other("Missing name"))?;
            let mut count = 0;
            for base in std::iter::once(cwd.clone()).chain(std::env::split_paths(
                &std::env::var_os("PATH").unwrap_or_default(),
            )) {
                let p = base.join(name);
                for candidate in [p.clone(), p.with_extension("exe")] {
                    if candidate.is_file() {
                        writeln!(out, "{}", candidate.display())?;
                        count += 1;
                        if p.extension().is_some() {
                            break;
                        }
                    }
                }
            }
            if count == 0 {
                return Err(io::Error::other("No matches"));
            }
        }
        "cls" | "clear" | "clear-host" => write!(out, "\x1b[2J\x1b[H")?,
        "help" | "get-help" => writeln!(
            out,
            "echo, cd, pwd, dir, mkdir, type, copy, hostname, whoami, where, tree, fc, findstr, cls, exit{}",
            if ps {
                " · also Write-Output, Get-Location, Set-Location, Get-ChildItem, Get-Content, Copy-Item"
            } else {
                ""
            }
        )?,
        _ => return Err(io::Error::other(format!("Unsupported command: {command}"))),
    }
    Ok(None)
}
#[cfg(windows)]
fn machine_name() -> io::Result<String> {
    use windows_sys::Win32::System::SystemInformation::GetComputerNameExW;
    let mut wide = [0u16; 256];
    let mut size = wide.len() as u32;
    if unsafe { GetComputerNameExW(0, wide.as_mut_ptr(), &mut size) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(String::from_utf16_lossy(&wide[..size as usize]))
}
#[cfg(not(windows))]
fn machine_name() -> io::Result<String> {
    Ok(fs::read_to_string("/proc/sys/kernel/hostname")?
        .trim()
        .to_string())
}
#[cfg(windows)]
fn user_name() -> io::Result<String> {
    use windows_sys::Win32::Security::Authentication::Identity::GetUserNameExW;
    let mut wide = [0u16; 1024];
    let mut size = wide.len() as u32;
    if unsafe { GetUserNameExW(2, wide.as_mut_ptr(), &mut size) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(String::from_utf16_lossy(
        &wide[..wide.iter().position(|&c| c == 0).unwrap_or(wide.len())],
    ))
}
#[cfg(not(windows))]
fn user_name() -> io::Result<String> {
    std::env::var("USER").map_err(io::Error::other)
}

fn invoke(ps: bool) -> io::Result<i32> {
    let mut cwd = std::env::current_dir()?;
    let mut args = std::env::args()
        .skip(if rust_mode() { 2 } else { 1 })
        .collect::<Vec<_>>();
    let mut out = io::stdout();
    if !ps {
        let exe = std::env::current_exe()?;
        if let Some(stem) = exe.file_stem().and_then(|s| s.to_str()) {
            let alias = stem.to_ascii_lowercase();
            if ["hostname", "whoami", "where", "tree", "fc", "findstr"].contains(&alias.as_str()) {
                args.insert(0, alias);
            }
        }
    }
    if let Some(flag) = args.first().map(|s| s.to_ascii_lowercase()) {
        let keep = flag == "/k";
        if ["/c", "/k", "-command", "-c"].contains(&flag.as_str()) {
            args.remove(0);
            if args.len() == 1 {
                args = words(&args[0], ps)?;
            }
            if let Some(code) = main_command(&args, ps, &mut cwd, &mut out)? {
                return Ok(code);
            }
            if !keep {
                return Ok(0);
            }
        } else {
            return Ok(main_command(&args, ps, &mut cwd, &mut out)?.unwrap_or(0));
        }
    }
    use std::io::IsTerminal;
    let input = io::stdin();
    let interactive = input.is_terminal();
    if interactive {
        writeln!(
            out,
            "WiRusto {} · preview · help",
            if ps { "PowerShell" } else { "CMD" }
        )?;
    }
    let mut input = input.lock();
    let mut line = String::new();
    let mut status = 0;
    loop {
        if interactive {
            write!(out, "{}{}> ", if ps { "PS " } else { "" }, cwd.display())?;
            out.flush()?;
        }
        line.clear();
        if input.read_line(&mut line)? == 0 {
            return Ok(status);
        }
        match words(&line, ps).and_then(|cmd| main_command(&cmd, ps, &mut cwd, &mut out)) {
            Ok(Some(code)) => return Ok(code),
            Ok(None) => status = 0,
            Err(err) => {
                eprintln!("{err}");
                status = 1;
            }
        }
    }
}

#[cfg(windows)]
fn full_engine(ps: bool) -> io::Result<i32> {
    use std::{
        ffi::OsString,
        os::windows::{ffi::OsStringExt, process::CommandExt},
        process::Command,
    };
    use windows_sys::Win32::System::{
        Console::*, Environment::GetCommandLineW, SystemInformation::GetSystemDirectoryW,
    };
    unsafe extern "system" fn control(event: u32) -> i32 {
        i32::from(matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT))
    }
    let mut dir = [0u16; 32768];
    let n = unsafe { GetSystemDirectoryW(dir.as_mut_ptr(), dir.len() as u32) } as usize;
    if n == 0 || n >= dir.len() {
        return Err(io::Error::last_os_error());
    }
    let dir = PathBuf::from(OsString::from_wide(&dir[..n]));
    let exe = dir.join(if ps {
        "WindowsPowerShell/v1.0/powershell.exe"
    } else {
        "cmd.exe"
    });
    let args = unsafe {
        let ptr = GetCommandLineW();
        let len = (0..).find(|i| *ptr.add(*i) == 0).unwrap();
        std::slice::from_raw_parts(ptr, len)
    };
    let mut quoted = false;
    let tail = args
        .iter()
        .position(|&c| {
            if c == 34 {
                quoted = !quoted;
            }
            !quoted && matches!(c, 9 | 32)
        })
        .map(|i| &args[i + 1..])
        .unwrap_or(&[]);
    let mut command = Command::new(&exe);
    command.env("ComSpec", dir.join("cmd.exe"));
    if !tail.is_empty() {
        command.raw_arg(OsString::from_wide(tail));
    }
    unsafe {
        SetConsoleCtrlHandler(Some(control), 1);
    }
    let mut original = None;
    if tail.iter().all(|&c| matches!(c, 9 | 32)) {
        if let Some((foreground, background)) = console_style::load(ps) {
            unsafe {
                let output = GetStdHandle(STD_OUTPUT_HANDLE);
                let mut info: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
                if GetConsoleScreenBufferInfo(output, &mut info) != 0
                    && SetConsoleTextAttribute(
                        output,
                        u16::from(background) * 16 + u16::from(foreground),
                    ) != 0
                {
                    original = Some((output, info.wAttributes));
                }
            }
        }
    }
    let status = command.status();
    if let Some((output, color)) = original {
        unsafe {
            SetConsoleTextAttribute(output, color);
        }
    }
    Ok(status?.code().unwrap_or(1))
}

fn rust_mode() -> bool {
    std::env::args_os().nth(1).is_some_and(|v| v == "--rust")
}
fn execute(ps: bool) -> io::Result<i32> {
    #[cfg(windows)]
    {
        let stem = std::env::current_exe()?
            .file_stem()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !rust_mode()
            && !["hostname", "whoami", "where", "tree", "fc", "findstr"]
                .iter()
                .any(|name| stem == *name)
        {
            return full_engine(ps);
        }
    }
    invoke(ps)
}
pub fn run(ps: bool) -> i32 {
    match execute(ps) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("{err}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quotes_and_errors() {
        assert_eq!(
            words("copy \"Мои файлы.txt\" \"x y.txt\"", false).unwrap(),
            ["copy", "Мои файлы.txt", "x y.txt"]
        );
        assert_eq!(
            words("Write-Output 'two words'", true).unwrap(),
            ["Write-Output", "two words"]
        );
        assert!(words("dir | where x", false).is_err());
        assert!(words("dir \"broken", false).is_err());
    }
}
