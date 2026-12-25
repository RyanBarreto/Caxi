//! The application picker's data: merging what is running with what is
//! installed, searching, filtering, sorting and a small bounded icon cache.
//! Windows-specific collection lives in the backend.

use std::collections::VecDeque;

use crate::profile::normalize_exe;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppEntry {
    /// Friendly name, e.g. `Google Chrome`.
    pub name: String,
    /// Normalised file name, e.g. `chrome.exe`.
    pub exe: String,
    /// Full path, empty when unknown.
    pub path: String,
    pub running: bool,
    pub installed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppFilter {
    #[default]
    All,
    Running,
    Installed,
    /// Programs brought to the front since Caxi started (kept in memory only).
    Recent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppSort {
    /// Running programs first, then alphabetical.
    #[default]
    Relevance,
    NameAsc,
    NameDesc,
}

/// One entry per executable name, because that is what a profile matches.
/// Friendly names of installed programs win over those read from processes;
/// the path of the running copy wins over the installed one.
pub fn merge(installed: Vec<AppEntry>, running: Vec<AppEntry>) -> Vec<AppEntry> {
    let mut out: Vec<AppEntry> = Vec::new();
    let mut add = |mut e: AppEntry, live: bool| {
        e.exe = normalize_exe(&e.exe);
        if e.exe.is_empty() || e.exe == "caxi.exe" {
            return;
        }
        if e.name.trim().is_empty() {
            e.name = e.exe.trim_end_matches(".exe").to_string();
        }
        match out.iter_mut().find(|o| o.exe == e.exe) {
            Some(o) => {
                o.running |= e.running;
                o.installed |= e.installed;
                if !e.path.is_empty() && (live || o.path.is_empty()) {
                    o.path = e.path;
                }
            }
            None => out.push(e),
        }
    };
    for e in installed {
        add(e, false);
    }
    for e in running {
        add(e, true);
    }
    out
}

/// Indices of `apps` to show. `query` matches any part of the friendly or
/// executable name, ignoring case. `recent` is most-recent first.
pub fn visible(
    apps: &[AppEntry],
    query: &str,
    filter: AppFilter,
    sort: AppSort,
    recent: &[String],
) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    let rank = |a: &AppEntry| recent.iter().position(|r| *r == a.exe);
    let mut out: Vec<usize> = (0..apps.len())
        .filter(|&i| {
            let a = &apps[i];
            (q.is_empty() || a.name.to_lowercase().contains(&q) || a.exe.contains(&q))
                && match filter {
                    AppFilter::All => true,
                    AppFilter::Running => a.running,
                    AppFilter::Installed => a.installed,
                    AppFilter::Recent => rank(a).is_some(),
                }
        })
        .collect();
    out.sort_by_cached_key(|&i| {
        let a = &apps[i];
        let group = match (sort, filter) {
            (AppSort::Relevance, AppFilter::Recent) => rank(a).unwrap_or(usize::MAX),
            (AppSort::Relevance, _) => usize::from(!a.running),
            _ => 0,
        };
        (group, a.name.to_lowercase(), a.exe.clone())
    });
    if sort == AppSort::NameDesc {
        out.reverse();
    }
    out
}

/// Keeps the newest `cap` executables, most recent first. Never persisted.
pub fn remember_recent(list: &mut Vec<String>, exe: &str, cap: usize) {
    if exe.is_empty() {
        return;
    }
    list.retain(|e| e != exe);
    list.insert(0, exe.to_string());
    list.truncate(cap);
}

/// A least-recently-inserted cache with a hard entry limit.
pub struct BoundedCache<V> {
    cap: usize,
    items: VecDeque<(String, V)>,
}

impl<V> BoundedCache<V> {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            items: VecDeque::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        self.items.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn insert(&mut self, key: String, value: V) {
        self.items.retain(|(k, _)| *k != key);
        if self.items.len() == self.cap {
            self.items.pop_front();
        }
        self.items.push_back((key, value));
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, exe: &str, running: bool) -> AppEntry {
        AppEntry {
            name: name.into(),
            exe: exe.into(),
            path: format!("C:\\{exe}"),
            running,
            installed: !running,
        }
    }

    fn sample() -> Vec<AppEntry> {
        merge(
            vec![
                app("Visual Studio Code", "Code.exe", false),
                app("Google Chrome", "chrome.exe", false),
                app("Notepad++", "notepad++.exe", false),
            ],
            vec![
                app("Chrome", "CHROME.EXE", true),
                app("Discord", "Discord.exe", true),
                app("Caxi", "caxi.exe", true),
            ],
        )
    }

    fn names(a: &[AppEntry], v: Vec<usize>) -> Vec<&str> {
        v.into_iter().map(|i| a[i].name.as_str()).collect()
    }

    #[test]
    fn merge_removes_duplicates_and_caxi_itself() {
        let a = sample();
        assert_eq!(a.len(), 4);
        let chrome = a.iter().find(|e| e.exe == "chrome.exe").unwrap();
        assert!(chrome.running && chrome.installed);
        assert_eq!(chrome.name, "Google Chrome");
        assert_eq!(chrome.path, "C:\\CHROME.EXE");
    }

    #[test]
    fn search_uses_friendly_and_executable_names() {
        let a = sample();
        let find = |q| names(&a, visible(&a, q, AppFilter::All, AppSort::NameAsc, &[]));
        assert_eq!(find("STUDIO"), ["Visual Studio Code"]);
        assert_eq!(find("code.e"), ["Visual Studio Code"]);
        assert_eq!(find("pad+"), ["Notepad++"]);
        assert!(find("zzz").is_empty());
    }

    #[test]
    fn filters_and_sorting() {
        let a = sample();
        let v = |f, s| names(&a, visible(&a, "", f, s, &["code.exe".to_string()]));
        assert_eq!(
            v(AppFilter::All, AppSort::Relevance),
            [
                "Discord",
                "Google Chrome",
                "Notepad++",
                "Visual Studio Code"
            ]
        );
        assert_eq!(
            v(AppFilter::Running, AppSort::NameDesc),
            ["Google Chrome", "Discord"]
        );
        assert_eq!(v(AppFilter::Installed, AppSort::NameAsc).len(), 3);
        assert_eq!(
            v(AppFilter::Recent, AppSort::Relevance),
            ["Visual Studio Code"]
        );
    }

    #[test]
    fn recent_list_and_cache_are_bounded() {
        let mut r = Vec::new();
        for e in ["a", "b", "a", "c"] {
            remember_recent(&mut r, e, 2);
        }
        assert_eq!(r, ["c", "a"]);
        let mut c = BoundedCache::new(2);
        for k in ["a", "b", "c"] {
            c.insert(k.into(), 1);
        }
        assert_eq!(c.len(), 2);
        assert!(c.get("a").is_none() && c.get("c").is_some());
    }
}
