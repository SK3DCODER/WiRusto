#[path = "../shared/win_resource.rs"]
mod win_resource;
use std::{env, fs::File, io, path::PathBuf};
fn main() -> io::Result<()> {
    win_resource::resource(true)?;
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-env-changed=WIRUSTO_BIN");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return Ok(());
    }
    let bin = env::var_os("WIRUSTO_BIN")
        .map(PathBuf::from)
        .expect("Set WIRUSTO_BIN to the directory containing the release executables");
    for name in [
        "explorer.exe",
        "taskmgr.exe",
        "wirusto-cmd.exe",
        "wirusto-powershell.exe",
        "wirusto-desktop.exe",
    ] {
        let path = bin.join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        let src = if name == "wirusto-desktop.exe" && !path.exists() {
            None
        } else {
            Some(File::open(path)?)
        };
        let mut src = src;
        let mut packed = flate2::write::GzEncoder::new(
            File::create(out.join(name))?,
            flate2::Compression::best(),
        );
        if let Some(ref mut exe) = src {
            io::copy(exe, &mut packed)?;
        }
        packed.finish()?;
    }
    Ok(())
}
