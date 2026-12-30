use crate::fs_ops::{self, Entry};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
};

pub struct Job {
    pub results: mpsc::Receiver<(Vec<Entry>, bool)>,
    cancel: Arc<AtomicBool>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub fn start(root: PathBuf, hidden: bool, query: String) -> std::io::Result<Job> {
    let (tx, results) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    std::thread::Builder::new()
        .name("folder search".into())
        .spawn(move || {
            let q = query.trim().to_lowercase();
            let mut hits = Vec::new();
            let mut stack = vec![root];
            let mut partial = false;
            'walk: while let Some(dir) = stack.pop() {
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(items) = std::fs::read_dir(dir) else {
                    partial = true;
                    continue;
                };
                for item in items {
                    if flag.load(Ordering::Relaxed) {
                        return;
                    }
                    let Ok(item) = item else {
                        partial = true;
                        continue;
                    };
                    let Some(entry) = fs_ops::entry(item, hidden, "") else {
                        continue;
                    };
                    if entry.is_dir && can_descend(&entry.path) {
                        if stack.len() < 10000 {
                            stack.push(entry.path.clone())
                        } else {
                            partial = true;
                        }
                    }
                    if entry.name.to_lowercase().contains(&q) {
                        hits.push(entry);
                        if hits.len() >= 10000 {
                            partial = true;
                            break 'walk;
                        }
                    }
                }
            }
            let _ = tx.send((hits, partial));
        })?;
    Ok(Job { results, cancel })
}
fn can_descend(path: &std::path::Path) -> bool {
    let Ok(m) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    m.is_dir() && !m.is_symlink()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_results_do_not_follow_loops() {
        let root = std::env::temp_dir().join(format!("wirusto-search-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let dir = root.join("folder");
        std::fs::create_dir(&dir).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&root, dir.join("loop")).unwrap();
        let file = dir.join("ПРИМЕР.txt");
        std::fs::write(&file, b"x").unwrap();
        let job = start(root.clone(), false, "пример".into()).unwrap();
        let (hits, partial) = job
            .results
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        assert!(!partial);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, file);
        std::fs::remove_dir_all(root).unwrap();
    }
}
