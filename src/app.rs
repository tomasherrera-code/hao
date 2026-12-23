use std::collections::{HashMap, HashSet};

use crate::cleaner::{CacheEntry, CleanReport};
use crate::pkg::{EnvironmentTools, PackageDetails, PackageItem, PackageSource};
use crate::theme::{Theme, ThemeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Install,
    Uninstall,
    Cleaner,
}

impl AppMode {
    pub fn next(self) -> Self {
        match self {
            Self::Install => Self::Uninstall,
            Self::Uninstall => Self::Cleaner,
            Self::Cleaner => Self::Install,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ModalState {
    ConfirmInstall {
        items: Vec<PackageItem>,
        cmd_preview: String,
    },
    ConfirmUninstall {
        items: Vec<PackageItem>,
        cmd_preview: String,
        related_targets: Vec<String>,
    },
    ProtectedSystem {
        item: PackageItem,
        reason: String,
    },
    ConfirmClean {
        entries: Vec<CacheEntry>,
        total_bytes: u64,
    },
}

pub struct App {
    pub mode: AppMode,
    /// `None` means All detected package managers; `Some(src)` filters to one manager.
    pub source_filter: Option<PackageSource>,
    pub theme_id: ThemeId,
    pub theme: Theme,
    pub tools: EnvironmentTools,

    pub installed_packages: Vec<PackageItem>,
    pub available_packages: Vec<PackageItem>,
    pub online_packages: Vec<PackageItem>,
    /// Filtered entries referencing `(from_online, index)` into `available_packages` or `online_packages`,
    /// or `(false, index)` into `installed_packages`.
    pub filtered_refs: Vec<(bool, usize)>,
    pub selected: usize,

    /// Multi-selection set for batch install / uninstall via Space.
    pub selected_pkg_keys: HashSet<(PackageSource, String)>,

    pub cache_entries: Vec<CacheEntry>,
    pub filtered_cache_indices: Vec<usize>,
    pub cache_selected: usize,
    pub loading_caches: bool,
    pub last_clean_report: Option<CleanReport>,

    pub search_query: String,
    pub search_active: bool,
    pub only_removable: bool,

    pub details_cache: HashMap<(PackageSource, String), PackageDetails>,
    pub loading_installed: bool,
    pub loading_available: bool,
    pub loading_online: bool,
    pub last_online_query: String,
    pub loading_detail_key: Option<(PackageSource, String)>,

    pub modal: Option<ModalState>,
    pub status_notice: Option<String>,
    pub should_quit: bool,
}

impl App {
    pub fn new(tools: EnvironmentTools) -> Self {
        let theme_id = ThemeId::Chill;
        Self {
            mode: AppMode::Uninstall,
            source_filter: None,
            theme_id,
            theme: Theme::from_id(theme_id),
            tools,
            installed_packages: Vec::new(),
            available_packages: Vec::new(),
            online_packages: Vec::new(),
            filtered_refs: Vec::new(),
            selected: 0,
            selected_pkg_keys: HashSet::new(),
            cache_entries: Vec::new(),
            filtered_cache_indices: Vec::new(),
            cache_selected: 0,
            loading_caches: true,
            last_clean_report: None,
            search_query: String::new(),
            search_active: false,
            only_removable: false,
            details_cache: HashMap::new(),
            loading_installed: true,
            loading_available: true,
            loading_online: false,
            last_online_query: String::new(),
            loading_detail_key: None,
            modal: None,
            status_notice: None,
            should_quit: false,
        }
    }

    pub fn cycle_theme(&mut self) {
        self.theme_id = self.theme_id.next();
        self.theme = Theme::from_id(self.theme_id);
        self.status_notice = Some(format!("Theme: {}", self.theme_id.label()));
    }

    pub fn cycle_mode(&mut self) {
        self.mode = self.mode.next();
        self.selected = 0;
        self.cache_selected = 0;
        self.selected_pkg_keys.clear();
        self.refilter();
    }

    pub fn set_mode(&mut self, mode: AppMode) {
        if self.mode != mode {
            self.mode = mode;
            self.selected = 0;
            self.cache_selected = 0;
            self.selected_pkg_keys.clear();
            self.refilter();
        }
    }

    pub fn cycle_source(&mut self, forward: bool) {
        let sources = &self.tools.detected_sources;
        if sources.is_empty() {
            self.source_filter = None;
            return;
        }
        self.source_filter = match self.source_filter {
            None => {
                if forward {
                    Some(sources[0])
                } else {
                    Some(sources[sources.len() - 1])
                }
            }
            Some(cur) => {
                let pos = sources.iter().position(|&s| s == cur);
                match pos {
                    Some(i) if forward => {
                        if i + 1 < sources.len() {
                            Some(sources[i + 1])
                        } else {
                            None
                        }
                    }
                    Some(i) => {
                        if i > 0 {
                            Some(sources[i - 1])
                        } else {
                            None
                        }
                    }
                    None => None,
                }
            }
        };
        self.selected = 0;
        self.refilter();
    }

    pub fn select_source_shortcut(&mut self, digit: usize) {
        if digit == 0 {
            self.source_filter = None;
        } else if let Some(&src) = self.tools.detected_sources.get(digit - 1) {
            self.source_filter = Some(src);
        } else {
            return;
        }
        self.selected = 0;
        self.refilter();
    }

    pub fn toggle_removable_filter(&mut self) {
        if self.mode == AppMode::Uninstall {
            self.only_removable = !self.only_removable;
            self.selected = 0;
            self.refilter();
        }
    }

    pub fn refilter(&mut self) {
        let q = self.search_query.trim().to_lowercase();

        if self.mode == AppMode::Cleaner {
            self.filtered_cache_indices = self
                .cache_entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| {
                    if q.is_empty() {
                        true
                    } else {
                        entry.name.to_lowercase().contains(&q)
                            || entry.category.label().to_lowercase().contains(&q)
                            || entry.path.to_string_lossy().to_lowercase().contains(&q)
                    }
                })
                .map(|(idx, _)| idx)
                .collect();

            if self.filtered_cache_indices.is_empty() {
                self.cache_selected = 0;
            } else if self.cache_selected >= self.filtered_cache_indices.len() {
                self.cache_selected = self.filtered_cache_indices.len() - 1;
            }
            return;
        }

        let filter = self.source_filter;
        let only_removable = self.mode == AppMode::Uninstall && self.only_removable;
        let matches_item = |item: &PackageItem| -> bool {
            if let Some(src) = filter
                && item.source != src
            {
                return false;
            }
            if only_removable && item.is_system {
                return false;
            }
            if q.is_empty() {
                true
            } else {
                item.title.to_lowercase().contains(&q)
                    || item.id.to_lowercase().contains(&q)
                    || item.repo.to_lowercase().contains(&q)
                    || item.source.label().to_lowercase().contains(&q)
                    || item.summary.to_lowercase().contains(&q)
            }
        };

        self.filtered_refs.clear();
        match self.mode {
            AppMode::Uninstall | AppMode::Cleaner => {
                for (idx, item) in self.installed_packages.iter().enumerate() {
                    if matches_item(item) {
                        self.filtered_refs.push((false, idx));
                    }
                }
            }
            AppMode::Install => {
                for (idx, item) in self.online_packages.iter().enumerate() {
                    if matches_item(item) {
                        self.filtered_refs.push((true, idx));
                    }
                }
                for (idx, item) in self.available_packages.iter().enumerate() {
                    if matches_item(item) {
                        self.filtered_refs.push((false, idx));
                    }
                }
            }
        }

        if self.filtered_refs.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.filtered_refs.len() {
            self.selected = self.filtered_refs.len() - 1;
        }
    }

    pub fn item_at_ref(&self, r: (bool, usize)) -> Option<&PackageItem> {
        let (is_online, idx) = r;
        match self.mode {
            AppMode::Install if is_online => self.online_packages.get(idx),
            AppMode::Install => self.available_packages.get(idx),
            AppMode::Uninstall | AppMode::Cleaner => self.installed_packages.get(idx),
        }
    }

    pub fn selected_item(&self) -> Option<&PackageItem> {
        let r = *self.filtered_refs.get(self.selected)?;
        self.item_at_ref(r)
    }

    pub fn is_pkg_checked(&self, item: &PackageItem) -> bool {
        self.selected_pkg_keys
            .contains(&(item.source, item.id.clone()))
    }

    pub fn toggle_current_pkg_selection(&mut self) {
        let Some(item) = self.selected_item().cloned() else {
            return;
        };
        let key = (item.source, item.id.clone());

        match self.mode {
            AppMode::Uninstall => {
                if item.is_system {
                    self.status_notice = Some(format!(
                        "{} is a protected system package and cannot be selected",
                        item.title
                    ));
                    return;
                }
                if !self.selected_pkg_keys.remove(&key) {
                    self.selected_pkg_keys.insert(key);
                }
            }
            AppMode::Install => {
                if item.installed {
                    self.status_notice = Some(format!("{} is already installed", item.title));
                    return;
                }
                if !self.selected_pkg_keys.remove(&key) {
                    self.selected_pkg_keys.insert(key);
                }
            }
            AppMode::Cleaner => {}
        }
    }

    pub fn clear_pkg_selections(&mut self) {
        self.selected_pkg_keys.clear();
        self.status_notice = Some("Selection cleared".to_string());
    }

    /// Returns all checked packages in `selected_pkg_keys` (deduped), or the focused package if none checked.
    pub fn action_target_items(&self) -> Vec<PackageItem> {
        if self.selected_pkg_keys.is_empty() {
            return self.selected_item().cloned().into_iter().collect();
        }

        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let pools: &[&Vec<PackageItem>] = match self.mode {
            AppMode::Install => &[&self.online_packages, &self.available_packages],
            AppMode::Uninstall | AppMode::Cleaner => &[&self.installed_packages],
        };

        for pool in pools {
            for item in *pool {
                let key = (item.source, item.id.clone());
                if self.selected_pkg_keys.contains(&key) && seen.insert(key) {
                    out.push(item.clone());
                }
            }
        }
        out
    }

    pub fn selected_cache_entry(&self) -> Option<&CacheEntry> {
        let idx = *self.filtered_cache_indices.get(self.cache_selected)?;
        self.cache_entries.get(idx)
    }

    pub fn toggle_current_cache_selection(&mut self) {
        if let Some(&idx) = self.filtered_cache_indices.get(self.cache_selected)
            && let Some(entry) = self.cache_entries.get_mut(idx)
        {
            entry.selected = !entry.selected;
        }
    }

    pub fn toggle_all_user_caches(&mut self) {
        let any_unselected = self
            .filtered_cache_indices
            .iter()
            .filter_map(|&idx| self.cache_entries.get(idx))
            .any(|e| !e.requires_sudo && !e.selected);

        for &idx in &self.filtered_cache_indices {
            if let Some(entry) = self.cache_entries.get_mut(idx)
                && !entry.requires_sudo
            {
                entry.selected = any_unselected;
            }
        }
    }

    pub fn selected_cache_targets(&self) -> Vec<CacheEntry> {
        let checked: Vec<CacheEntry> = self
            .cache_entries
            .iter()
            .filter(|e| e.selected)
            .cloned()
            .collect();
        if !checked.is_empty() {
            return checked;
        }
        self.selected_cache_entry().cloned().into_iter().collect()
    }

    pub fn cache_totals(&self) -> (u64, u64, usize) {
        let total_bytes: u64 = self.cache_entries.iter().map(|e| e.size_bytes).sum();
        let selected_bytes: u64 = self
            .cache_entries
            .iter()
            .filter(|e| e.selected)
            .map(|e| e.size_bytes)
            .sum();
        let selected_count = self.cache_entries.iter().filter(|e| e.selected).count();
        (total_bytes, selected_bytes, selected_count)
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.mode == AppMode::Cleaner {
            if self.filtered_cache_indices.is_empty() {
                self.cache_selected = 0;
                return;
            }
            let len = self.filtered_cache_indices.len() as isize;
            self.cache_selected = (self.cache_selected as isize + delta).clamp(0, len - 1) as usize;
            return;
        }

        if self.filtered_refs.is_empty() {
            self.selected = 0;
            return;
        }
        let len = self.filtered_refs.len() as isize;
        self.selected = (self.selected as isize + delta).clamp(0, len - 1) as usize;
    }

    pub fn jump_top(&mut self) {
        if self.mode == AppMode::Cleaner {
            self.cache_selected = 0;
        } else {
            self.selected = 0;
        }
    }

    pub fn jump_bottom(&mut self) {
        if self.mode == AppMode::Cleaner {
            if !self.filtered_cache_indices.is_empty() {
                self.cache_selected = self.filtered_cache_indices.len() - 1;
            }
        } else if !self.filtered_refs.is_empty() {
            self.selected = self.filtered_refs.len() - 1;
        }
    }

    pub fn counts_summary(&self) -> (usize, usize, usize) {
        let total = self.filtered_refs.len();
        let mut system = 0usize;
        let mut removable = 0usize;
        for &r in &self.filtered_refs {
            if let Some(item) = self.item_at_ref(r) {
                if item.is_system {
                    system += 1;
                } else if item.installed {
                    removable += 1;
                }
            }
        }
        (total, removable, system)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaner::CacheCategory;
    use std::path::PathBuf;

    fn mock_tools() -> EnvironmentTools {
        EnvironmentTools {
            has_pacman: true,
            aur_helper: Some("yay".into()),
            has_flatpak: true,
            has_npm: true,
            has_pnpm: false,
            has_bun: false,
            has_cargo: true,
            has_pipx: false,
            has_uv: false,
            has_go: false,
            has_gem: false,
            detected_sources: vec![
                PackageSource::Pacman,
                PackageSource::Aur,
                PackageSource::Flatpak,
                PackageSource::Npm,
                PackageSource::Cargo,
            ],
        }
    }

    #[test]
    fn multiselect_protects_system_packages_and_collects_checked_items() {
        let mut app = App::new(mock_tools());
        app.installed_packages = vec![
            PackageItem {
                id: "bash".into(),
                title: "bash".into(),
                repo: "local".into(),
                version: "5.3".into(),
                source: PackageSource::Pacman,
                installed: true,
                is_system: true,
                system_reason: Some("base".into()),
                summary: String::new(),
            },
            PackageItem {
                id: "neovim".into(),
                title: "neovim".into(),
                repo: "local".into(),
                version: "0.11".into(),
                source: PackageSource::Pacman,
                installed: true,
                is_system: false,
                system_reason: None,
                summary: String::new(),
            },
            PackageItem {
                id: "gentle-pi".into(),
                title: "gentle-pi".into(),
                repo: "npm-global".into(),
                version: "5.4.0".into(),
                source: PackageSource::Npm,
                installed: true,
                is_system: false,
                system_reason: None,
                summary: String::new(),
            },
        ];
        app.refilter();

        // Try selecting protected system package -> blocked
        app.selected = 0;
        app.toggle_current_pkg_selection();
        assert!(app.selected_pkg_keys.is_empty());

        // Select neovim and gentle-pi
        app.selected = 1;
        app.toggle_current_pkg_selection();
        app.selected = 2;
        app.toggle_current_pkg_selection();
        assert_eq!(app.selected_pkg_keys.len(), 2);
        assert_eq!(app.action_target_items().len(), 2);
    }

    #[test]
    fn dynamic_source_filter_cycles_and_filters_detected_managers() {
        let mut app = App::new(mock_tools());
        assert_eq!(app.source_filter, None);
        app.cycle_source(true);
        assert_eq!(app.source_filter, Some(PackageSource::Pacman));
        app.select_source_shortcut(4);
        assert_eq!(app.source_filter, Some(PackageSource::Npm));
        app.select_source_shortcut(0);
        assert_eq!(app.source_filter, None);
    }

    #[test]
    fn cleaner_mode_filters_and_sums_selected_cache_bytes() {
        let mut app = App::new(mock_tools());
        app.mode = AppMode::Cleaner;
        app.cache_entries = vec![
            CacheEntry {
                name: "zen".into(),
                category: CacheCategory::AppCache,
                path: PathBuf::from("/home/user/.cache/zen"),
                size_bytes: 2048,
                file_count: 10,
                selected: true,
                requires_sudo: false,
                description: "Zen browser cache".into(),
                clean_children_only: false,
                sudo_command: None,
            },
            CacheEntry {
                name: "pip".into(),
                category: CacheCategory::AppCache,
                path: PathBuf::from("/home/user/.cache/pip"),
                size_bytes: 1024,
                file_count: 5,
                selected: false,
                requires_sudo: false,
                description: "Pip cache".into(),
                clean_children_only: false,
                sudo_command: None,
            },
        ];
        app.refilter();
        assert_eq!(app.filtered_cache_indices.len(), 2);
        assert_eq!(app.cache_totals(), (3072, 2048, 1));
    }
}
