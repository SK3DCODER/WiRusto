use crate::fs_ops;
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Transfer {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
}
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
pub struct Pending {
    pub thread: std::thread::JoinHandle<(Transfer, Vec<PathBuf>, Vec<String>)>,
    pub dir: PathBuf,
    pub count: usize,
    pub completed: Arc<AtomicUsize>,
    #[cfg(windows)]
    pub sequence: Option<std::num::NonZeroU32>,
}
impl Pending {
    pub fn start(
        dir: PathBuf,
        mut transfer: Transfer,
        ctx: eframe::egui::Context,
    ) -> io::Result<Self> {
        let completed = Arc::new(AtomicUsize::new(0));
        let counter = completed.clone();
        let target = dir.clone();
        let count = transfer.paths.len();
        #[cfg(windows)]
        let sequence = clipboard_win::seq_num();
        let thread = std::thread::Builder::new()
            .name("file-transfer".into())
            .spawn(move || {
                let (created, errors) = transfer.apply(&target, &counter);
                ctx.request_repaint();
                (transfer, created, errors)
            })?;
        Ok(Self {
            thread,
            dir,
            count,
            completed,
            #[cfg(windows)]
            sequence,
        })
    }
}

impl Transfer {
    pub fn text(&self) -> String {
        self.paths
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\r\n")
    }
    // Remove only successful moves from the queue. A retry must not move a
    // different file that later reuses an old source path.
    pub fn apply(&mut self, dir: &Path, progress: &AtomicUsize) -> (Vec<PathBuf>, Vec<String>) {
        let mut errors = vec![];
        let mut created = vec![];
        self.paths.retain(|src| {
            let result = (|| -> io::Result<PathBuf> {
                let name = src
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or(io::ErrorKind::InvalidInput)?;
                if !src.is_absolute() {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                if self.cut && src.parent() == Some(dir) {
                    return Ok(src.clone());
                }
                let dst = fs_ops::unique_name(dir, name);
                if self.cut {
                    std::fs::rename(src, &dst)?
                } else {
                    fs_ops::copy_recursive(src, &dst)?
                }
                Ok(dst)
            })();
            progress.fetch_add(1, Ordering::Relaxed);
            match result {
                Ok(dst) => {
                    created.push(dst);
                    !self.cut
                }
                Err(e) => {
                    errors.push(format!("{} — {e}", src.display()));
                    true
                }
            }
        });
        (created, errors)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_moves_only_failed_items() {
        let dir = std::env::temp_dir().join(format!("wirusto-batch-{}", std::process::id()));
        let dst = dir.join("out");
        std::fs::create_dir(&dir).unwrap();
        std::fs::create_dir(&dst).unwrap();
        let a = dir.join("a");
        let b = dir.join("b");
        std::fs::write(&a, b"a").unwrap();
        let mut op = Transfer {
            paths: vec![a.clone(), b.clone()],
            cut: true,
        };
        let (ok, err) = op.apply(&dst, &AtomicUsize::new(0));
        assert_eq!(ok, vec![dst.join("a")]);
        assert_eq!(err.len(), 1);
        assert_eq!(op.paths, vec![b.clone()]);
        std::fs::write(&a, b"other").unwrap();
        std::fs::write(&b, b"b").unwrap();
        assert!(op.apply(&dst, &AtomicUsize::new(0)).1.is_empty());
        assert!(a.exists());
        assert!(op.paths.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
