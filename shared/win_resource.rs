//! Generate small 32-bit Windows icons and mark per-user tools asInvoker.
use std::{env, fs, io, path::PathBuf, process::Command};
pub fn resource(loader: bool) -> io::Result<()> {
    println!("cargo:rerun-if-changed=../shared/win_resource.rs");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return Ok(());
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut ico = vec![0, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
    for word in [
        40u32 + 64 * 64 * 4 + 512,
        22,
        40,
        64,
        128,
        0x200001,
        0,
        0,
        0,
        0,
        0,
        0,
    ] {
        ico.extend(word.to_le_bytes());
    }
    let mut rgba = vec![0; 16384];
    for y in (0i32..64).rev() {
        for x in 0i32..64 {
            let mut pixel = [0u8; 4];
            if loader {
                for (cy, color) in [
                    (44, [130, 114, 249, 255]),
                    (32, [81, 148, 255, 255]),
                    (20, [107, 218, 255, 255]),
                ] {
                    if (x - 32).abs() + 2 * (y - cy).abs() <= 30 {
                        pixel = color
                    }
                }
            } else if (2..62).contains(&x) && (9..55).contains(&y) {
                pixel = if (x - 19 + (y - 32).abs()).abs() <= 2 && (15..=34).contains(&x)
                    || (32..50).contains(&x) && (42..46).contains(&y)
                {
                    [239, 246, 255, 255]
                } else if y < 15 {
                    [81, 148, 255, 255]
                } else {
                    [30, 34, 45, 255]
                };
            }
            let k = ((y * 64 + x) * 4) as usize;
            rgba[k..k + 4].copy_from_slice(&pixel);
            ico.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    ico.extend([0; 512]);
    fs::write(out.join("app.ico"), ico)?;
    fs::write(out.join("app.rgba"), rgba)?;
    fs::write(
        out.join("app.manifest"),
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
</assembly>"#,
    )?;
    fs::write(
        out.join("app.rc"),
        "1 ICON \"app.ico\"\n1 24 \"app.manifest\"\n",
    )?;
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let file = if msvc { "app.res" } else { "app.o" };
    let status = if msvc {
        Command::new("rc.exe")
            .args(["/nologo", "/fo", "app.res", "app.rc"])
            .current_dir(&out)
            .status()?
    } else {
        Command::new("x86_64-w64-mingw32-windres")
            .args(["app.rc", "-O", "coff", "-o", "app.o"])
            .current_dir(&out)
            .status()?
    };
    if !status.success() {
        return Err(io::Error::other("resource compiler failed"));
    }
    println!("cargo:rustc-link-arg-bins={}", out.join(file).display());
    Ok(())
}
