//! Selection follows paths across sorting and refreshes. Keyboard focus may
//! move independently of selection when Ctrl is held.
use crate::fs_ops::Entry;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct Selection {
    paths: HashSet<PathBuf>,
    pub focus: Option<PathBuf>,
    anchor: Option<PathBuf>,
    pub reveal: bool,
}
impl Selection {
    pub fn len(&self) -> usize {
        self.paths.len()
    }
    pub fn contains(&self, path: &Path) -> bool {
        self.paths.contains(path)
    }
    pub fn one(&self) -> Option<&PathBuf> {
        if self.len() == 1 {
            self.paths.iter().next()
        } else {
            None
        }
    }
    pub fn clear(&mut self) {
        *self = Self::default()
    }
    pub fn replace(&mut self, paths: Vec<PathBuf>) {
        self.focus = paths.last().cloned();
        self.anchor = paths.first().cloned();
        self.paths = paths.into_iter().collect();
        self.reveal = true;
    }
    pub fn retain_visible(&mut self, rows: &[Entry]) {
        if self.paths.is_empty() && self.focus.is_none() && self.anchor.is_none() {
            return;
        }
        let visible: HashSet<_> = rows.iter().map(|e| &e.path).collect();
        self.paths.retain(|p| visible.contains(p));
        self.anchor = self.anchor.take().filter(|p| visible.contains(p));
        self.focus = self.focus.take().filter(|p| visible.contains(p));
    }
    pub fn targets(&self, rows: &[Entry]) -> Vec<PathBuf> {
        rows.iter()
            .filter(|e| self.contains(&e.path))
            .map(|e| e.path.clone())
            .collect()
    }
    pub fn all(&mut self, rows: &[Entry], invert: bool) {
        let paths = rows
            .iter()
            .filter(|e| !invert || !self.contains(&e.path))
            .map(|e| e.path.clone())
            .collect();
        self.replace(paths);
        self.reveal = false;
    }
    pub fn choose(&mut self, rows: &[Entry], index: usize, ctrl: bool, shift: bool) {
        let Some(row) = rows.get(index) else { return };
        if shift {
            let start = rows
                .iter()
                .position(|e| Some(&e.path) == self.anchor.as_ref())
                .unwrap_or(0);
            if !ctrl {
                self.paths.clear()
            }
            self.paths.extend(
                rows[start.min(index)..=start.max(index)]
                    .iter()
                    .map(|e| e.path.clone()),
            );
        } else {
            self.anchor = Some(row.path.clone());
            if !ctrl {
                self.paths.clear()
            }
            if !self.paths.remove(&row.path) {
                self.paths.insert(row.path.clone());
            }
        }
        self.focus = Some(row.path.clone());
    }
    pub fn move_to(&mut self, rows: &[Entry], index: usize, ctrl: bool, shift: bool) {
        if ctrl && !shift {
            self.focus = rows.get(index).map(|e| e.path.clone())
        } else {
            self.choose(rows, index, ctrl, shift)
        }
        self.reveal = true;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn rows() -> Vec<Entry> {
        (0..6)
            .map(|n| Entry {
                path: n.to_string().into(),
                name: n.to_string(),
                size: n,
                is_dir: false,
                is_hidden: false,
                modified: 0,
                ext: String::new(),
            })
            .collect()
    }
    #[test]
    fn range_toggle_and_reverse() {
        let r = rows();
        let mut s = Selection::default();
        s.choose(&r, 4, false, false);
        s.choose(&r, 1, false, true);
        assert_eq!(s.len(), 4);
        s.choose(&r, 3, false, true);
        assert_eq!(s.len(), 2);
        s.choose(&r, 3, true, false);
        assert_eq!(s.one(), Some(&r[4].path));
        s.move_to(&r, 0, true, false);
        assert_eq!(s.one(), Some(&r[4].path));
        s.choose(&r, 0, true, false);
        assert_eq!(s.len(), 2);
    }
    #[test]
    fn filtered_items_never_participate_in_operations() {
        let mut r = rows();
        let mut s = Selection::default();
        s.all(&r, false);
        s.retain_visible(&r[2..]);
        assert_eq!(s.len(), 4);
        s.all(&r, true);
        r.reverse();
        assert_eq!(s.targets(&r), vec![PathBuf::from("1"), PathBuf::from("0")]);
        s.retain_visible(&[]);
        assert_eq!(s.len(), 0);
    }
}
