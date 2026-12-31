use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

/// Resolve bare commands from WiRusto launchers. Full paths still select their exact application.
pub fn resolve(program: &OsStr) -> PathBuf {
    let alias = Path::new(program);
    if alias.components().count() != 1 {
        return alias.into();
    }
    let Some(name) = program.to_str() else {
        return alias.into();
    };
    let name = name.to_ascii_lowercase();
    let app = match name.strip_suffix(".exe").unwrap_or(&name) {
        "explorer" => "WiRusto Explorer.exe",
        "taskmgr" => "WiRusto Task Manager.exe",
        "cmd" => "WiRusto CMD.exe",
        "powershell" => "WiRusto PowerShell.exe",
        _ => return alias.into(),
    };
    std::env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name(app))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| alias.into())
}
