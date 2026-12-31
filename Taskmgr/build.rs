use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/taskmgr.ico");
    println!("cargo:rerun-if-changed=assets/taskmgr.manifest");
    println!("cargo:rerun-if-changed=assets/taskmgr.rc");

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res_path = out_dir.join("taskmgr.res");

    if std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-gnu") {
        let obj = out_dir.join("taskmgr.o");
        let status = Command::new("x86_64-w64-mingw32-windres")
            .args(["-Iassets", "assets/taskmgr.rc", "-O", "coff", "-o"])
            .arg(&obj)
            .status();
        if matches!(status,Ok(s) if s.success()) {
            println!("cargo:rustc-link-arg-bins={}", obj.display());
        }
    } else if let Some(rc) = find_rc() {
        let status = Command::new(rc)
            .args(["/nologo", "/fo"])
            .arg(&res_path)
            .arg("assets/taskmgr.rc")
            .status();
        if matches!(status, Ok(s) if s.success()) {
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
        }
    }
}

fn find_rc() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let entries = std::fs::read_dir(kits).ok()?;
    let mut best: Option<PathBuf> = None;
    for e in entries.flatten() {
        let p = e.path().join("x64").join("rc.exe");
        if p.exists() {
            best = Some(p);
        }
    }
    best
}
