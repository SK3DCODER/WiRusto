#[cfg(windows)]
use super::native;
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
#[cfg(test)]
#[cfg(not(windows))]
mod native {
    use super::*;
    pub fn link(path: &Path, target: &Path, _args: &str) -> io::Result<()> {
        fs::write(path, target.to_str().unwrap())
    }
    pub fn points_to(path: &Path, target: &Path) -> bool {
        fs::read_to_string(path).unwrap_or_default() == target.to_str().unwrap()
    }
}
pub const FILES: [&str; 5] = [
    "WiRusto Explorer.exe",
    "WiRusto Task Manager.exe",
    "WiRusto CMD.exe",
    "WiRusto PowerShell.exe",
    "WiRusto Desktop.exe",
];
const ORIGINAL: [&str; 4] = ["explorer.exe", "Taskmgr.exe", "cmd.exe", "powershell.exe"];
const DESKTOP_LINKS: [(&str, &str); 3] = [
    ("WiRusto Выполнить.lnk", "--run"),
    ("WiRusto Блокнот.lnk", "--editor"),
    ("Панель WiRusto.lnk", "--bar"),
];
pub struct Layout {
    pub root: PathBuf,
    pub programs: PathBuf,
    pub desktop: Option<PathBuf>,
    pub system: [PathBuf; 4],
}
fn write_new(path: &Path, mut data: impl Read) -> io::Result<()> {
    let mut file = fs::File::create_new(path)?;
    if let Err(e) = io::copy(&mut data, &mut file).and_then(|_| file.flush()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}
fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}
fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    let temp = path.with_extension("wirusto-tmp");
    write_new(&temp, data)?;
    fs::rename(&temp, path).inspect_err(|_| {
        let _ = fs::remove_file(temp);
    })
}
impl Layout {
    fn menu(&self) -> PathBuf {
        self.programs.join("WiRusto")
    }
    fn backup(&self) -> PathBuf {
        self.root.join("Backup")
    }
    // Stable slots also let recovery work after an interrupted install.
    fn candidates(&self) -> Vec<(usize, Option<PathBuf>)> {
        let mut out = vec![];
        for (i, names) in [
            &["File Explorer", "Explorer", "Проводник"][..],
            &["Task Manager", "Taskmgr", "Диспетчер задач"],
            &["Command Prompt", "cmd", "Командная строка"],
            &["Windows PowerShell", "PowerShell"],
        ]
        .iter()
        .enumerate()
        {
            for dir in [
                self.desktop.clone(),
                Some(self.programs.clone()),
                Some(self.programs.join("System Tools")),
                Some(self.programs.join("Accessories")),
            ] {
                for name in *names {
                    out.push((i, dir.as_ref().map(|p| p.join(format!("{name}.lnk")))))
                }
            }
        }
        out
    }
    fn generated(&self, i: usize) -> PathBuf {
        self.root.join(FILES[i]).with_extension("lnk")
    }
    pub fn install(&self, switch: bool, payload: [&[u8]; 5]) -> io::Result<usize> {
        fs::create_dir_all(self.root.parent().unwrap())?;
        fs::create_dir(&self.root)?;
        if let Err(e) = write_new(&self.root.join("wirusto.owner"), b"WiRusto 0.2".as_slice()) {
            let _ = fs::remove_dir(&self.root);
            return Err(e);
        }
        let result = self.populate(switch, payload);
        if let Err(e) = &result {
            if let Err(rollback) = self.uninstall() {
                return Err(io::Error::other(format!(
                    "{e} · Восстановление — {rollback}"
                )));
            }
        }
        result
    }
    /// Validate everything before touching the installed EXEs. Preserve shortcuts and originals.
    pub fn update_apps(&self, version: &str, payload: [&[u8]; 5]) -> io::Result<()> {
        if fs::read(self.root.join("wirusto.owner"))? != b"WiRusto 0.2"
            || !self.root.join("installed").is_file()
        {
            return Err(io::Error::other("Сначала установите WiRusto"));
        }
        let stage = self.root.join(".update");
        fs::create_dir(&stage)?;
        let mut exchanged = Vec::with_capacity(FILES.len());
        let result = (|| {
            for (i, bytes) in payload.into_iter().enumerate() {
                let file = stage.join(FILES[i]);
                write_new(
                    &file,
                    flate2::read::GzDecoder::new(bytes).take(16 * 1024 * 1024 + 1),
                )?;
                let mut exe = fs::File::open(file)?;
                let mut magic = [0; 2];
                exe.read_exact(&mut magic)?;
                if magic != *b"MZ" || exe.metadata()?.len() > 16 * 1024 * 1024 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
            }
            for (i, name) in FILES.iter().enumerate() {
                let current = self.root.join(name);
                let backup = stage.join(format!("{i}.previous"));
                let existed = current.try_exists()?;
                if existed {
                    fs::rename(&current, &backup)?;
                }
                exchanged.push((i, existed));
                fs::rename(stage.join(name), current)?;
            }
            replace(&self.root.join("installed"), version.as_bytes())
        })();
        if result.is_err() {
            for (i, existed) in exchanged.into_iter().rev() {
                let current = self.root.join(FILES[i]);
                let restored = if existed {
                    fs::rename(stage.join(format!("{i}.previous")), current)
                } else {
                    remove(&current)
                };
                if let Err(e) = restored {
                    return Err(io::Error::other(format!(
                        "Резервные файлы сохранены в {}. {e}",
                        stage.display()
                    )));
                }
            }
        }
        let _ = fs::remove_dir_all(stage);
        result
    }

    pub fn repair_shortcuts(&self, desktop: bool) -> io::Result<()> {
        if fs::read(self.root.join("wirusto.owner"))? != b"WiRusto 0.2"
            || !self.root.join("installed").is_file()
            || !self.root.join("menu.owner").is_file()
        {
            return Err(io::Error::other("Установка WiRusto не завершена"));
        }
        fs::create_dir_all(self.menu())?;
        for (i, name) in FILES[..4].iter().enumerate() {
            let generated = self.generated(i);
            if !generated.try_exists()? {
                let target = self.root.join(name);
                if !target.is_file() {
                    return Err(io::Error::other(format!("Не найден {name}")));
                }
                native::link(&generated, &target, "")?;
            }
            Self::copy_shortcut(&generated, &self.menu().join(name).with_extension("lnk"))?;
        }
        for (name, args) in DESKTOP_LINKS {
            let generated = self.root.join(name);
            if !generated.try_exists()? {
                let target = self.root.join(FILES[4]);
                if !target.is_file() {
                    return Err(io::Error::other("Не найдена Панель WiRusto"));
                }
                native::link(&generated, &target, args)?;
            }
            Self::copy_shortcut(&generated, &self.menu().join(name))?;
        }
        if desktop {
            let folder = self
                .desktop
                .as_ref()
                .ok_or_else(|| io::Error::other("Рабочий стол недоступен"))?;
            Self::copy_shortcut(
                &self.root.join("Панель WiRusto.lnk"),
                &folder.join("Панель WiRusto.lnk"),
            )?;
            #[cfg(windows)]
            native::refresh_folder(folder);
        }
        #[cfg(windows)]
        native::refresh_folder(&self.programs);
        Ok(())
    }

    fn copy_shortcut(source: &Path, target: &Path) -> io::Result<()> {
        let data = fs::read(source)?;
        match fs::read(target) {
            Ok(existing) if existing == data => Ok(()),
            Ok(_) => Err(io::Error::other(format!(
                "Уже существует другой ярлык {}",
                target.display()
            ))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => write_new(target, data.as_slice()),
            Err(e) => Err(e),
        }
    }

    fn populate(&self, switch: bool, payload: [&[u8]; 5]) -> io::Result<usize> {
        write_new(
            &self.root.join("fluent-LICENSE.txt"),
            include_bytes!("../../shared/fluent-LICENSE.txt").as_slice(),
        )?;
        fs::create_dir(self.backup())?;
        for (original, path) in ORIGINAL.iter().zip(&self.system) {
            write_new(&self.backup().join(original), fs::File::open(path)?)?;
        }
        for (i, data) in payload.into_iter().enumerate() {
            let exe = self.root.join(FILES[i]);
            write_new(&exe, flate2::read::GzDecoder::new(data))?;
            if fs::metadata(&exe)?.len() == 0 {
                return Err(io::Error::other("Пустой пакет приложения"));
            }
            if i < 4 {
                native::link(&self.generated(i), &exe, "")?;
            }
        }
        for (name, args) in DESKTOP_LINKS {
            native::link(&self.root.join(name), &self.root.join(FILES[4]), args)?;
        }
        fs::create_dir_all(&self.programs)?;
        fs::create_dir(self.menu())?;
        write_new(&self.root.join("menu.owner"), b"1".as_slice())?;
        for (i, name) in FILES[..4].iter().enumerate() {
            let dst = self.menu().join(name).with_extension("lnk");
            write_new(&dst, fs::File::open(self.generated(i))?)?;
        }
        for (name, _) in DESKTOP_LINKS {
            write_new(
                &self.menu().join(name),
                fs::File::open(self.root.join(name))?,
            )?;
        }
        let mut count = 0;
        if switch {
            for (slot, (i, path)) in self.candidates().into_iter().enumerate() {
                let Some(path) = path else { continue };
                if !path
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() < 1024 * 1024)
                    || !native::points_to(&path, &self.system[i])
                {
                    continue;
                }
                let old = fs::read(&path)?;
                write_new(&self.backup().join(format!("{slot}.lnk")), old.as_slice())?;
                if fs::read(&path)? != old {
                    return Err(io::Error::other("Ярлык изменился"));
                }
                replace(&path, &fs::read(self.generated(i))?)?;
                count += 1;
            }
        }
        write_new(
            &self.root.join("installed"),
            env!("CARGO_PKG_VERSION").as_bytes(),
        )?;
        Ok(count)
    }
    pub fn uninstall(&self) -> io::Result<()> {
        if fs::read(self.root.join("wirusto.owner"))? != b"WiRusto 0.2" {
            return Err(io::Error::other("Чужой каталог"));
        }
        let owns = self.root.join("menu.owner").try_exists()?;
        for (slot, (i, path)) in self.candidates().into_iter().enumerate() {
            let saved = self.backup().join(format!("{slot}.lnk"));
            if !saved.try_exists()? {
                continue;
            }
            let path = path.ok_or_else(|| io::Error::other("Рабочий стол недоступен"))?;
            let old = fs::read(&saved)?;
            if path.try_exists()? {
                let current = fs::read(&path)?;
                if current != old {
                    if current != fs::read(self.generated(i))?
                        && !native::points_to(&path, &self.root.join(FILES[i]))
                    {
                        return Err(io::Error::other(format!(
                            "Изменён ярлык {}",
                            path.display()
                        )));
                    }
                    replace(&path, &old)?;
                }
            } else {
                write_new(&path, old.as_slice())?
            }
            remove(&saved)?;
        }
        if let Some(folder) = &self.desktop {
            let link = folder.join("Панель WiRusto.lnk");
            let source = self.root.join("Панель WiRusto.lnk");
            if link.try_exists()? && source.try_exists()? && fs::read(&link)? == fs::read(&source)?
            {
                remove(&link)?;
            }
        }
        remove(&self.root.join("installed"))?;
        for (name, _) in DESKTOP_LINKS {
            let backup = self.root.join(name);
            let link = self.menu().join(name);
            if owns && backup.exists() && link.exists() && fs::read(&link)? == fs::read(&backup)? {
                remove(&link)?
            }
            remove(&backup)?;
        }
        for (i, name) in FILES[..4].iter().enumerate() {
            let link = self.menu().join(name).with_extension("lnk");
            if owns
                && link.try_exists()?
                && self.generated(i).exists()
                && (fs::read(&link)? == fs::read(self.generated(i))?
                    || native::points_to(&link, &self.root.join(name)))
            {
                remove(&link)?
            }
            remove(&self.root.join(name))?;
            remove(&self.generated(i))?;
            remove(&self.backup().join(ORIGINAL[i]))?;
        }
        remove(&self.root.join(FILES[4]))?;
        if owns {
            let _ = fs::remove_dir(self.menu());
            remove(&self.root.join("menu.owner"))?;
        }
        remove(&self.root.join("fluent-LICENSE.txt"))?;
        if self.backup().exists() {
            fs::remove_dir(self.backup())?;
        }
        if fs::read_dir(&self.root)?.count() != 1 {
            return Err(io::Error::other("В каталоге остались дополнительные файлы"));
        }
        remove(&self.root.join("wirusto.owner"))?;
        fs::remove_dir(&self.root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};
    fn exercise(id: &str, check: impl FnOnce(Layout, &[u8], PathBuf)) {
        #[cfg(windows)]
        let _apt = native::Apartment::init().unwrap();
        let base = std::env::temp_dir().join(format!("WiRusto тест {} {id}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let layout = Layout {
            root: base.join("WiRusto"),
            desktop: Some(base.clone()),
            programs: base.join("Programs"),
            system: ORIGINAL.map(|n| base.join(n)),
        };
        for p in &layout.system {
            fs::write(p, b"original").unwrap()
        }
        let link = base.join("Проводник.lnk");
        native::link(&link, &layout.system[0], "").unwrap();
        let mut zip = GzEncoder::new(Vec::new(), Compression::fast());
        zip.write_all(b"app").unwrap();
        check(layout, &zip.finish().unwrap(), link);
        for n in ORIGINAL {
            assert_eq!(fs::read(base.join(n)).unwrap(), b"original");
        }
        fs::remove_dir_all(base).unwrap()
    }
    #[test]
    fn update_and_rollback_leave_originals_and_links_intact() {
        exercise("update", |layout, initial, link| {
            layout.install(true, [initial; 5]).unwrap();
            let before = fs::read(&link).unwrap();
            let desktop = layout.desktop.as_ref().unwrap().join("Панель WiRusto.lnk");
            fs::remove_file(layout.menu().join("Панель WiRusto.lnk")).unwrap();
            layout.repair_shortcuts(true).unwrap();
            assert!(desktop.exists());
            assert!(layout.menu().join("Панель WiRusto.lnk").exists());
            let package = |bytes: &[u8]| {
                let mut zip = GzEncoder::new(Vec::new(), Compression::fast());
                zip.write_all(bytes).unwrap();
                zip.finish().unwrap()
            };
            let invalid = package(b"wrong");
            let new = package(b"MZnew");
            assert!(layout
                .update_apps("0.2.1", [&new, &new, &invalid, &new, &new])
                .is_err());
            assert_eq!(fs::read(layout.root.join(FILES[0])).unwrap(), b"app");
            fs::remove_file(layout.root.join(FILES[0])).unwrap();
            layout.update_apps("0.2.1", [&new; 5]).unwrap();
            let previous = package(b"MZold");
            layout.update_apps("0.2.0", [&previous; 5]).unwrap();
            assert_eq!(fs::read(layout.root.join("installed")).unwrap(), b"0.2.0");
            assert_eq!(fs::read(layout.root.join(FILES[4])).unwrap(), b"MZold");
            assert_eq!(fs::read(&link).unwrap(), before);
            assert_eq!(
                fs::read(layout.backup().join(ORIGINAL[0])).unwrap(),
                b"original"
            );
            layout.uninstall().unwrap();
            assert!(!desktop.exists());
        });
    }

    #[test]
    fn alongside() {
        exercise("side", |l, data, link| {
            let before = fs::read(&link).unwrap();
            assert_eq!(l.install(false, [data; 5]).unwrap(), 0);
            assert_eq!(fs::read(&link).unwrap(), before);
            for i in 0..4 {
                assert_eq!(fs::read(l.root.join(FILES[i])).unwrap(), b"app");
                assert_eq!(fs::read(l.backup().join(ORIGINAL[i])).unwrap(), b"original");
            }
            assert!(l.install(false, [data; 5]).is_err());
            l.uninstall().unwrap();
            assert!(!l.root.exists());
            assert_eq!(fs::read(&link).unwrap(), before);
        })
    }
    #[test]
    fn switch_and_restore() {
        exercise("switch", |l, data, link| {
            let before = fs::read(&link).unwrap();
            assert_eq!(l.install(true, [data; 5]).unwrap(), 1);
            assert!(native::points_to(&link, &l.root.join(FILES[0])));
            let ours = fs::read(&link).unwrap();
            fs::write(&link, b"user changes").unwrap();
            assert!(l.uninstall().is_err());
            assert_eq!(fs::read(&link).unwrap(), b"user changes");
            fs::write(&link, ours).unwrap();
            l.uninstall().unwrap();
            assert_eq!(fs::read(&link).unwrap(), before);
        })
    }
    #[test]
    fn corrupt_payload_rolls_back() {
        exercise("bad", |l, data, _| {
            assert!(l.install(true, [data, b"bad", data, data, data]).is_err());
            assert!(!l.root.exists());
        })
    }
    #[test]
    fn preexisting_menu_is_preserved() {
        exercise("collision", |l, data, _| {
            fs::create_dir_all(l.menu()).unwrap();
            let p = l.menu().join("WiRusto CMD.lnk");
            fs::write(&p, b"mine").unwrap();
            assert!(l.install(true, [data; 5]).is_err());
            assert_eq!(fs::read(p).unwrap(), b"mine");
            assert!(!l.root.exists());
        })
    }
    #[test]
    fn unknown_directory_is_preserved() {
        exercise("owner", |l, _, _| {
            fs::create_dir(&l.root).unwrap();
            let p = l.root.join(FILES[1]);
            fs::write(&p, b"mine").unwrap();
            assert!(l.uninstall().is_err());
            assert_eq!(fs::read(p).unwrap(), b"mine");
        })
    }
}
