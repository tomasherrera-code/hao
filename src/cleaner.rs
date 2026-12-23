use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheCategory {
    PacmanCache,
    AurCache,
    FlatpakCache,
    AppCache,
    Trash,
}

impl CacheCategory {
    pub fn short_tag(self) -> &'static str {
        match self {
            Self::PacmanCache => "PAC",
            Self::AurCache => "AUR",
            Self::FlatpakCache => "FLP",
            Self::AppCache => "APP",
            Self::Trash => "TRS",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PacmanCache => "Pacman Cache",
            Self::AurCache => "AUR Build Cache",
            Self::FlatpakCache => "Flatpak Cache",
            Self::AppCache => "Program Cache",
            Self::Trash => "Trash",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CacheEntry {
    pub name: String,
    pub category: CacheCategory,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub file_count: usize,
    pub selected: bool,
    pub requires_sudo: bool,
    pub description: String,
    /// When true, delete children inside `path` instead of removing `path` itself.
    pub clean_children_only: bool,
    /// Optional explicit command to clean (used for sudo pacman/paccache).
    pub sudo_command: Option<(String, Vec<String>)>,
}

#[derive(Debug, Clone, Default)]
pub struct CleanReport {
    pub freed_bytes: u64,
    pub cleaned_items: usize,
    pub errors: Vec<String>,
}

/// Formats a byte count into human-readable units.
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;

    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// Computes recursive size and file count for a filesystem path without following symlinks.
pub fn measure_path(path: &Path) -> (u64, usize) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return (0, 0);
    };
    if meta.file_type().is_symlink() {
        return (meta.len(), 1);
    }
    if meta.is_file() {
        return (meta.len(), 1);
    }
    if !meta.is_dir() {
        return (0, 0);
    }

    let mut total_bytes = 0u64;
    let mut total_files = 0usize;
    let Ok(entries) = fs::read_dir(path) else {
        return (0, 0);
    };

    for entry in entries.flatten() {
        let p = entry.path();
        let (b, c) = measure_path(&p);
        total_bytes = total_bytes.saturating_add(b);
        total_files = total_files.saturating_add(c);
    }
    (total_bytes, total_files)
}

/// Scans all dynamic program caches, AUR build caches, Flatpak caches, Trash, and Pacman pkg cache.
pub fn scan_all_caches() -> Vec<CacheEntry> {
    let mut entries = Vec::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let cache_root = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".cache")));

    // 1. Scan Pacman package cache (/var/cache/pacman/pkg)
    let pacman_pkg_dir = PathBuf::from("/var/cache/pacman/pkg");
    if pacman_pkg_dir.exists() {
        let (size_bytes, file_count) = measure_path(&pacman_pkg_dir);
        if size_bytes > 0 {
            let (old_count, old_hint) = probe_paccache_dry_run();
            if old_count > 0 {
                entries.push(CacheEntry {
                    name: "pacman (old versions)".into(),
                    category: CacheCategory::PacmanCache,
                    path: pacman_pkg_dir.clone(),
                    size_bytes: old_hint.unwrap_or(size_bytes),
                    file_count: old_count,
                    selected: false,
                    requires_sudo: true,
                    description: "Older Pacman package tarballs (keeps 1 latest version per package).".into(),
                    clean_children_only: true,
                    sudo_command: Some((
                        "sudo".into(),
                        vec!["paccache".into(), "-rk1".into()],
                    )),
                });
            }

            entries.push(CacheEntry {
                name: "pacman (all package cache)".into(),
                category: CacheCategory::PacmanCache,
                path: pacman_pkg_dir,
                size_bytes,
                file_count,
                selected: false,
                requires_sudo: true,
                description: "All cached .pkg.tar.zst installers downloaded by pacman/yay/paru.".into(),
                clean_children_only: true,
                sudo_command: Some((
                    "sudo".into(),
                    vec!["paccache".into(), "-rk0".into()],
                )),
            });
        }
    }

    // 2. Scan every program cache under ~/.cache (including newly downloaded/installed programs)
    if let Some(root) = &cache_root
        && let Ok(dir) = fs::read_dir(root)
    {
        for item in dir.flatten() {
            let path = item.path();
            let Some(name_os) = path.file_name() else {
                continue;
            };
            let name = name_os.to_string_lossy().into_owned();
            if is_protected_cache_name(&name) {
                continue;
            }

            let (size_bytes, file_count) = measure_path(&path);
            if size_bytes == 0 {
                continue;
            }

            let (category, description) = classify_xdg_cache(&name);
            let default_selected = is_default_junk_cache(&name, category);

            entries.push(CacheEntry {
                name,
                category,
                path,
                size_bytes,
                file_count,
                selected: default_selected,
                requires_sudo: false,
                description,
                clean_children_only: false,
                sudo_command: None,
            });
        }
    }

    // 3. Scan per-app Flatpak caches (~/.var/app/*/cache)
    if let Some(h) = &home {
        let flatpak_apps = h.join(".var/app");
        if let Ok(dir) = fs::read_dir(&flatpak_apps) {
            for item in dir.flatten() {
                let app_dir = item.path();
                let cache_dir = app_dir.join("cache");
                if !cache_dir.is_dir() {
                    continue;
                }
                let (size_bytes, file_count) = measure_path(&cache_dir);
                if size_bytes == 0 {
                    continue;
                }
                let app_id = app_dir
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "flatpak-app".into());
                entries.push(CacheEntry {
                    name: format!("{app_id} (flatpak)"),
                    category: CacheCategory::FlatpakCache,
                    path: cache_dir,
                    size_bytes,
                    file_count,
                    selected: true,
                    requires_sudo: false,
                    description: format!("Sandboxed Flatpak cache files for {app_id}."),
                    clean_children_only: true,
                    sudo_command: None,
                });
            }
        }

        // 4. Scan Trash (~/.local/share/Trash)
        let trash_files = h.join(".local/share/Trash/files");
        if trash_files.exists() {
            let (size_bytes, file_count) = measure_path(&trash_files);
            if size_bytes > 0 {
                entries.push(CacheEntry {
                    name: "Trash".into(),
                    category: CacheCategory::Trash,
                    path: h.join(".local/share/Trash"),
                    size_bytes,
                    file_count,
                    selected: true,
                    requires_sudo: false,
                    description: "Deleted files waiting in your desktop Trash bin.".into(),
                    clean_children_only: true,
                    sudo_command: None,
                });
            }
        }
    }

    entries.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    entries
}

fn probe_paccache_dry_run() -> (usize, Option<u64>) {
    let Ok(out) = Command::new("paccache").args(["-dk1"]).output() else {
        return (0, None);
    };
    if !out.status.success() {
        return (0, None);
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    // Example: "==> finished dry run: 12 candidates (disk space saved: 120.5 MiB)"
    for line in stdout.lines() {
        if line.contains("candidates") {
            let count = line
                .split("finished dry run:")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .and_then(|n| n.parse::<usize>().ok())
                .unwrap_or(0);
            let bytes = parse_paccache_saved_bytes(line);
            return (count, bytes);
        }
    }
    (0, None)
}

fn parse_paccache_saved_bytes(line: &str) -> Option<u64> {
    let part = line.split("disk space saved:").nth(1)?;
    let cleaned = part.trim().trim_end_matches(')');
    let mut tokens = cleaned.split_whitespace();
    let num: f64 = tokens.next()?.parse().ok()?;
    let unit = tokens.next()?;
    let mult = match unit {
        "B" => 1.0,
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((num * mult) as u64)
}

fn is_protected_cache_name(name: &str) -> bool {
    matches!(
        name,
        "." | ".." | "dconf" | "gvfs" | "pipewire" | "pulse" | "ibus" | "fcitx"
    )
}

fn classify_xdg_cache(name: &str) -> (CacheCategory, String) {
    match name {
        "yay" | "paru" => (
            CacheCategory::AurCache,
            format!("AUR build cache, cloned PKGBUILDs, and source tarballs ({name})."),
        ),
        "flatpak" => (
            CacheCategory::FlatpakCache,
            "Flatpak appstream metadata and temporary download cache.".into(),
        ),
        "thumbnails" => (
            CacheCategory::AppCache,
            "Cached image/video preview thumbnails (safely regenerated as needed).".into(),
        ),
        "pip" | "uv" | "npm" | "yarn" | "pnpm" | "go-build" | "cargo" => (
            CacheCategory::AppCache,
            format!("Package manager / build download cache for {name}."),
        ),
        "mesa_shader_cache" | "nvidia" | "radv_builtin_shaders" => (
            CacheCategory::AppCache,
            "Compiled GPU shader cache (programs regenerate if needed).".into(),
        ),
        "fontconfig" => (
            CacheCategory::AppCache,
            "Fontconfig glyph index cache (regenerated automatically).".into(),
        ),
        _ => (
            CacheCategory::AppCache,
            format!("Program cache files stored by '{name}' in ~/.cache/{name}."),
        ),
    }
}

fn is_default_junk_cache(name: &str, category: CacheCategory) -> bool {
    if matches!(category, CacheCategory::AurCache | CacheCategory::FlatpakCache) {
        return true;
    }
    !matches!(name, "oh-my-zsh" | "zsh" | "nvim")
}

/// Cleans all non-sudo user cache entries and returns exact bytes freed.
pub fn clean_user_entries(entries: &[CacheEntry]) -> CleanReport {
    let mut report = CleanReport::default();

    for entry in entries {
        if entry.requires_sudo {
            continue;
        }
        let (before, _) = measure_path(&entry.path);
        let res = if entry.clean_children_only {
            clean_directory_children(&entry.path)
        } else if entry.path.is_dir() {
            fs::remove_dir_all(&entry.path)
        } else if entry.path.exists() {
            fs::remove_file(&entry.path)
        } else {
            Ok(())
        };

        match res {
            Ok(()) => {
                let (after, _) = measure_path(&entry.path);
                let freed = before.saturating_sub(after);
                report.freed_bytes = report.freed_bytes.saturating_add(freed);
                report.cleaned_items += 1;
            }
            Err(err) => {
                report
                    .errors
                    .push(format!("{}: {err}", entry.name));
            }
        }
    }

    report
}

fn clean_directory_children(dir: &Path) -> std::io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    // Special handling for Trash: clean `files/` and `info/` inside Trash.
    if dir.ends_with("Trash") {
        for sub in ["files", "info"] {
            let p = dir.join(sub);
            if p.is_dir() {
                clean_directory_children(&p)?;
            }
        }
        return Ok(());
    }

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_dir() && !meta.file_type().is_symlink() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("hao_test_{label}_{nanos}"));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn formats_bytes_human_readably() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KiB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MiB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GiB");
    }

    #[test]
    fn parses_paccache_dry_run_bytes() {
        let line = "==> finished dry run: 794 candidates (disk space saved: 2.11 GiB)";
        let parsed = parse_paccache_saved_bytes(line).unwrap();
        assert!(parsed > 2_000_000_000);
    }

    #[test]
    fn cleans_user_cache_and_reports_exact_freed_bytes() {
        let root = temp_dir("clean_user");
        let app_cache = root.join("sample_app");
        fs::create_dir_all(&app_cache).unwrap();
        let junk = app_cache.join("blob.cache");
        fs::write(&junk, vec![42u8; 4096]).unwrap();

        let (size, count) = measure_path(&app_cache);
        assert_eq!(size, 4096);
        assert_eq!(count, 1);

        let entry = CacheEntry {
            name: "sample_app".into(),
            category: CacheCategory::AppCache,
            path: app_cache.clone(),
            size_bytes: size,
            file_count: count,
            selected: true,
            requires_sudo: false,
            description: "test".into(),
            clean_children_only: false,
            sudo_command: None,
        };

        let report = clean_user_entries(&[entry]);
        assert_eq!(report.freed_bytes, 4096);
        assert_eq!(report.cleaned_items, 1);
        assert!(report.errors.is_empty());
        assert!(!app_cache.exists());

        let _ = fs::remove_dir_all(&root);
    }
}
