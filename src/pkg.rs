use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Package ecosystem / manager source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PackageSource {
    Pacman,
    Aur,
    Flatpak,
    Npm,
    Pnpm,
    Bun,
    Cargo,
    Pipx,
    Uv,
    Go,
    Gem,
}

impl PackageSource {
    pub fn short_tag(self) -> &'static str {
        match self {
            Self::Pacman => "PAC",
            Self::Aur => "AUR",
            Self::Flatpak => "FLP",
            Self::Npm => "NPM",
            Self::Pnpm => "PNP",
            Self::Bun => "BUN",
            Self::Cargo => "CRG",
            Self::Pipx => "PPX",
            Self::Uv => "UV ",
            Self::Go => "GO ",
            Self::Gem => "GEM",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pacman => "Pacman",
            Self::Aur => "AUR",
            Self::Flatpak => "Flatpak",
            Self::Npm => "npm",
            Self::Pnpm => "pnpm",
            Self::Bun => "bun",
            Self::Cargo => "Cargo",
            Self::Pipx => "pipx",
            Self::Uv => "uv",
            Self::Go => "Go",
            Self::Gem => "Gem",
        }
    }

    pub fn supports_live_search(self) -> bool {
        matches!(self, Self::Npm | Self::Cargo)
    }
}

/// Summary entry shown in the package list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageItem {
    /// Machine identifier used by the package manager (e.g. `neovim` or `org.mozilla.firefox`).
    pub id: String,
    /// Human-readable title shown in the UI.
    pub title: String,
    pub repo: String,
    pub version: String,
    pub source: PackageSource,
    pub installed: bool,
    pub is_system: bool,
    pub system_reason: Option<String>,
    pub summary: String,
}

/// Detailed metadata and usage hints for the right-hand inspector pane.
#[derive(Debug, Clone, Default)]
pub struct PackageDetails {
    pub id: String,
    pub title: String,
    pub version: String,
    pub source_label: String,
    pub repo: String,
    pub description: String,
    pub url: String,
    pub size: String,
    pub install_reason: String,
    pub depends_on: String,
    pub required_by: String,
    pub related_deps: Vec<String>,
    pub binaries: Vec<String>,
    pub usage_lines: Vec<String>,
    pub is_system: bool,
    pub system_reason: Option<String>,
}

/// Auto-detected package managers installed on the machine.
#[derive(Debug, Clone)]
pub struct EnvironmentTools {
    pub has_pacman: bool,
    pub aur_helper: Option<String>,
    pub has_flatpak: bool,
    pub has_npm: bool,
    pub has_pnpm: bool,
    pub has_bun: bool,
    pub has_cargo: bool,
    pub has_pipx: bool,
    pub has_uv: bool,
    pub has_go: bool,
    pub has_gem: bool,
    pub detected_sources: Vec<PackageSource>,
}

impl EnvironmentTools {
    pub fn detect() -> Self {
        let has_pacman = command_exists("pacman");
        let aur_helper = ["paru", "yay"]
            .into_iter()
            .find(|bin| command_exists(bin))
            .map(str::to_string);
        let has_flatpak = command_exists("flatpak");
        let has_npm = command_exists("npm");
        let has_pnpm = command_exists("pnpm");
        let has_bun = command_exists("bun");
        let has_cargo = command_exists("cargo");
        let has_pipx = command_exists("pipx");
        let has_uv = command_exists("uv");
        let has_go = command_exists("go");
        let has_gem = command_exists("gem");

        let mut detected_sources = Vec::new();
        if has_pacman {
            detected_sources.push(PackageSource::Pacman);
        }
        if aur_helper.is_some() {
            detected_sources.push(PackageSource::Aur);
        }
        if has_flatpak {
            detected_sources.push(PackageSource::Flatpak);
        }
        if has_npm {
            detected_sources.push(PackageSource::Npm);
        }
        if has_pnpm {
            detected_sources.push(PackageSource::Pnpm);
        }
        if has_bun {
            detected_sources.push(PackageSource::Bun);
        }
        if has_cargo {
            detected_sources.push(PackageSource::Cargo);
        }
        if has_pipx {
            detected_sources.push(PackageSource::Pipx);
        }
        if has_uv {
            detected_sources.push(PackageSource::Uv);
        }
        if has_go {
            detected_sources.push(PackageSource::Go);
        }
        if has_gem {
            detected_sources.push(PackageSource::Gem);
        }

        Self {
            has_pacman,
            aur_helper,
            has_flatpak,
            has_npm,
            has_pnpm,
            has_bun,
            has_cargo,
            has_pipx,
            has_uv,
            has_go,
            has_gem,
            detected_sources,
        }
    }
}

fn command_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn run_capture(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

const CORE_SYSTEM_EXACT: &[&str] = &[
    "amd-ucode",
    "archlinux-keyring",
    "base",
    "base-devel",
    "bash",
    "btrfs-progs",
    "bzip2",
    "ca-certificates",
    "ca-certificates-mozilla",
    "coreutils",
    "cryptsetup",
    "dbus",
    "device-mapper",
    "diffutils",
    "e2fsprogs",
    "efibootmgr",
    "filesystem",
    "findutils",
    "gawk",
    "gcc-libs",
    "gettext",
    "glibc",
    "gnupg",
    "grep",
    "grub",
    "gzip",
    "iana-etc",
    "intel-ucode",
    "iproute2",
    "iputils",
    "iwd",
    "kbd",
    "kmod",
    "less",
    "licenses",
    "limine",
    "linux",
    "linux-api-headers",
    "linux-firmware",
    "lvm2",
    "mkinitcpio",
    "networkmanager",
    "openssl",
    "pacman",
    "pam",
    "pambase",
    "pciutils",
    "polkit",
    "procps-ng",
    "psmisc",
    "sed",
    "shadow",
    "sudo",
    "systemd",
    "systemd-libs",
    "systemd-sysvcompat",
    "tar",
    "tzdata",
    "udev",
    "usbutils",
    "util-linux",
    "util-linux-libs",
    "wayland",
    "which",
    "wpa_supplicant",
    "xorg-server",
    "xz",
    "zlib",
    "zstd",
];

const CORE_SYSTEM_PREFIXES: &[&str] = &[
    "linux-cachyos",
    "linux-lts",
    "linux-zen",
    "linux-hardened",
    "linux-firmware-",
    "systemd-",
    "pacman-",
    "mesa",
    "vulkan-",
    "nvidia-",
    "pipewire",
    "wireplumber",
];

/// Classifies whether an installed package is a protected system package.
pub fn classify_system_package(
    name: &str,
    source: PackageSource,
    base_group: &HashSet<String>,
    explicit: &HashSet<String>,
) -> (bool, Option<String>) {
    if !matches!(source, PackageSource::Pacman | PackageSource::Aur) {
        return (false, None);
    }

    if base_group.contains(name) {
        return (true, Some("Part of Arch 'base' group".to_string()));
    }

    if CORE_SYSTEM_EXACT.contains(&name)
        || CORE_SYSTEM_PREFIXES.iter().any(|p| name.starts_with(p))
    {
        return (true, Some("Core OS / kernel / system runtime".to_string()));
    }

    if source == PackageSource::Pacman && !explicit.contains(name) {
        return (
            true,
            Some("Installed as a system/package dependency".to_string()),
        );
    }

    (false, None)
}

/// Loads all installed packages across every auto-detected package manager.
pub fn load_installed_packages(tools: &EnvironmentTools) -> Vec<PackageItem> {
    let mut items = Vec::new();

    if tools.has_pacman {
        let base_group = run_capture("pacman", &["-Qqg", "base"])
            .map(|s| s.lines().map(str::trim).map(str::to_string).collect())
            .unwrap_or_default();

        let explicit = run_capture("pacman", &["-Qqe"])
            .map(|s| s.lines().map(str::trim).map(str::to_string).collect())
            .unwrap_or_default();

        let foreign: HashSet<String> = run_capture("pacman", &["-Qqm"])
            .map(|s| s.lines().map(str::trim).map(str::to_string).collect())
            .unwrap_or_default();

        if let Some(q_out) = run_capture("pacman", &["-Q"]) {
            for line in q_out.lines() {
                let mut parts = line.split_whitespace();
                let (Some(name), Some(version)) = (parts.next(), parts.next()) else {
                    continue;
                };
                let source = if foreign.contains(name) {
                    PackageSource::Aur
                } else {
                    PackageSource::Pacman
                };
                let (is_system, system_reason) =
                    classify_system_package(name, source, &base_group, &explicit);
                let repo = if source == PackageSource::Aur {
                    "aur"
                } else {
                    "local"
                };
                items.push(PackageItem {
                    id: name.to_string(),
                    title: name.to_string(),
                    repo: repo.to_string(),
                    version: version.to_string(),
                    source,
                    installed: true,
                    is_system,
                    system_reason,
                    summary: String::new(),
                });
            }
        }
    }

    if tools.has_flatpak
        && let Some(fp_out) = run_capture(
            "flatpak",
            &[
                "list",
                "--app",
                "--columns=application,name,version,description",
            ],
        )
    {
        items.extend(parse_flatpak_list(&fp_out, true));
    }

    if tools.has_npm
        && let Some(npm_out) = run_capture("npm", &["ls", "-g", "--depth=0", "--json"])
    {
        items.extend(parse_npm_ls_json(&npm_out, PackageSource::Npm, "npm-global"));
    }

    if tools.has_pnpm
        && let Some(pnpm_out) = run_capture("pnpm", &["ls", "-g", "--depth=0", "--json"])
    {
        items.extend(parse_pnpm_ls_json(&pnpm_out));
    }

    if tools.has_bun
        && let Some(bun_out) = run_capture("bun", &["pm", "ls", "-g"])
    {
        items.extend(parse_bun_ls(&bun_out));
    }

    if tools.has_cargo
        && let Some(cargo_out) = run_capture("cargo", &["install", "--list"])
    {
        items.extend(parse_cargo_install_list(&cargo_out));
    }

    if tools.has_pipx
        && let Some(pipx_out) = run_capture("pipx", &["list", "--short"])
    {
        items.extend(parse_pipx_list(&pipx_out));
    }

    if tools.has_uv
        && let Some(uv_out) = run_capture("uv", &["tool", "list"])
    {
        items.extend(parse_uv_tool_list(&uv_out));
    }

    if tools.has_go {
        items.extend(scan_go_bins());
    }

    if tools.has_gem
        && let Some(gem_out) = run_capture("gem", &["list", "--local"])
    {
        items.extend(parse_gem_list(&gem_out));
    }

    items.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    items
}

/// Loads available packages across indexed offline/local catalogs (Pacman, AUR, Flatpak).
pub fn load_available_packages(
    tools: &EnvironmentTools,
    installed_map: &HashMap<(PackageSource, String), (bool, Option<String>)>,
) -> Vec<PackageItem> {
    let mut items = Vec::new();

    if tools.has_pacman
        && let Some(sl_out) = run_capture("pacman", &["-Sl"])
    {
        items.extend(parse_pacman_sl(&sl_out, installed_map));
    }

    if let Some(helper) = &tools.aur_helper
        && let Some(sla_out) = run_capture(helper, &["-Sla"])
    {
        items.extend(parse_aur_sla(&sla_out, installed_map));
    }

    if tools.has_flatpak
        && let Some(fp_out) = run_capture(
            "flatpak",
            &[
                "remote-ls",
                "--app",
                "--columns=application,name,description",
            ],
        )
    {
        let mut fp_items = parse_flatpak_list(&fp_out, false);
        for item in &mut fp_items {
            if installed_map.contains_key(&(PackageSource::Flatpak, item.id.clone())) {
                item.installed = true;
            }
        }
        items.extend(fp_items);
    }

    items
}

/// Searches live online package registries (npm, Cargo) for a user query.
pub fn search_online_packages(
    query: &str,
    source_filter: Option<PackageSource>,
    tools: &EnvironmentTools,
    installed_keys: &HashSet<(PackageSource, String)>,
) -> Vec<PackageItem> {
    let q = query.trim();
    if q.len() < 2 {
        return Vec::new();
    }

    let mut results = Vec::new();

    let want_npm = tools.has_npm && matches!(source_filter, None | Some(PackageSource::Npm));
    if want_npm
        && let Some(out) = run_capture("npm", &["search", "--json", "--searchlimit=20", q])
    {
        for mut item in parse_npm_search_json(&out) {
            if installed_keys.contains(&(PackageSource::Npm, item.id.clone())) {
                item.installed = true;
            }
            results.push(item);
        }
    }

    let want_cargo = tools.has_cargo && matches!(source_filter, None | Some(PackageSource::Cargo));
    if want_cargo
        && let Some(out) = run_capture("cargo", &["search", "--limit", "20", q])
    {
        for mut item in parse_cargo_search(&out) {
            if installed_keys.contains(&(PackageSource::Cargo, item.id.clone())) {
                item.installed = true;
            }
            results.push(item);
        }
    }

    results
}

pub fn parse_pacman_sl(
    output: &str,
    installed_map: &HashMap<(PackageSource, String), (bool, Option<String>)>,
) -> Vec<PackageItem> {
    let mut items = Vec::new();
    for line in output.lines() {
        let mut parts = line.split_whitespace();
        let (Some(repo), Some(name), Some(version)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let rest = parts.collect::<Vec<_>>().join(" ");
        let installed = rest.contains("[installed");
        let (is_system, system_reason) = installed_map
            .get(&(PackageSource::Pacman, name.to_string()))
            .cloned()
            .unwrap_or((false, None));

        items.push(PackageItem {
            id: name.to_string(),
            title: name.to_string(),
            repo: repo.to_string(),
            version: version.to_string(),
            source: PackageSource::Pacman,
            installed,
            is_system,
            system_reason,
            summary: String::new(),
        });
    }
    items
}

pub fn parse_aur_sla(
    output: &str,
    installed_map: &HashMap<(PackageSource, String), (bool, Option<String>)>,
) -> Vec<PackageItem> {
    let mut items = Vec::new();
    for line in output.lines() {
        let mut parts = line.split_whitespace();
        let (Some(repo), Some(name), Some(version)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let entry = installed_map.get(&(PackageSource::Aur, name.to_string()));
        let installed = entry.is_some();
        let (is_system, system_reason) = entry.cloned().unwrap_or((false, None));

        items.push(PackageItem {
            id: name.to_string(),
            title: name.to_string(),
            repo: repo.to_string(),
            version: version.to_string(),
            source: PackageSource::Aur,
            installed,
            is_system,
            system_reason,
            summary: String::new(),
        });
    }
    items
}

pub fn parse_flatpak_list(output: &str, installed: bool) -> Vec<PackageItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();

    for line in output.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.is_empty() {
            continue;
        }
        let id = cols[0].trim();
        if id.is_empty() || !seen.insert(id.to_string()) {
            continue;
        }

        let title = cols
            .get(1)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(id);

        let (version, summary) = if installed {
            (
                cols.get(2).map(|s| s.trim()).unwrap_or("").to_string(),
                cols.get(3).map(|s| s.trim()).unwrap_or("").to_string(),
            )
        } else {
            (
                "latest".to_string(),
                cols.get(2).map(|s| s.trim()).unwrap_or("").to_string(),
            )
        };

        items.push(PackageItem {
            id: id.to_string(),
            title: title.to_string(),
            repo: "flathub".to_string(),
            version,
            source: PackageSource::Flatpak,
            installed,
            is_system: false,
            system_reason: None,
            summary,
        });
    }
    items
}

pub fn parse_npm_ls_json(json_str: &str, source: PackageSource, repo: &str) -> Vec<PackageItem> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) else {
        return Vec::new();
    };
    let Some(deps) = val.get("dependencies").and_then(|d| d.as_object()) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for (name, meta) in deps {
        let version = meta
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        items.push(PackageItem {
            id: name.clone(),
            title: name.clone(),
            repo: repo.to_string(),
            version,
            source,
            installed: true,
            is_system: false,
            system_reason: None,
            summary: format!("Global {} package", source.label()),
        });
    }
    items
}

fn parse_pnpm_ls_json(json_str: &str) -> Vec<PackageItem> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) else {
        return Vec::new();
    };
    if let Some(arr) = val.as_array()
        && let Some(first) = arr.first()
    {
        return parse_npm_ls_json(&first.to_string(), PackageSource::Pnpm, "pnpm-global");
    }
    parse_npm_ls_json(json_str, PackageSource::Pnpm, "pnpm-global")
}

fn parse_bun_ls(output: &str) -> Vec<PackageItem> {
    let mut items = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim().trim_start_matches(['├', '└', '─', '│', ' ']);
        if let Some((name, version)) = trimmed.rsplit_once('@')
            && !name.is_empty()
            && !version.is_empty()
        {
            items.push(PackageItem {
                id: name.to_string(),
                title: name.to_string(),
                repo: "bun-global".to_string(),
                version: version.to_string(),
                source: PackageSource::Bun,
                installed: true,
                is_system: false,
                system_reason: None,
                summary: "Global bun package".to_string(),
            });
        }
    }
    items
}

pub fn parse_npm_search_json(json_str: &str) -> Vec<PackageItem> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) else {
        return Vec::new();
    };
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in arr {
        let Some(name) = entry.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let version = entry
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("latest")
            .to_string();
        let description = entry
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        items.push(PackageItem {
            id: name.to_string(),
            title: name.to_string(),
            repo: "npmjs".to_string(),
            version,
            source: PackageSource::Npm,
            installed: false,
            is_system: false,
            system_reason: None,
            summary: description,
        });
    }
    items
}

pub fn parse_cargo_install_list(output: &str) -> Vec<PackageItem> {
    let mut items = Vec::new();
    let mut current: Option<(String, String, Vec<String>)> = None;

    for line in output.lines() {
        if !line.starts_with(' ') && line.ends_with(':') {
            if let Some((name, ver, bins)) = current.take() {
                items.push(make_cargo_installed_item(name, ver, bins));
            }
            let header = line.trim_end_matches(':');
            let mut parts = header.split_whitespace();
            if let Some(name) = parts.next() {
                let ver = parts
                    .next()
                    .unwrap_or("")
                    .trim_start_matches('v')
                    .to_string();
                current = Some((name.to_string(), ver, Vec::new()));
            }
        } else if line.starts_with(' ')
            && let Some((_, _, ref mut bins)) = current
        {
            let bin = line.trim();
            if !bin.is_empty() {
                bins.push(bin.to_string());
            }
        }
    }
    if let Some((name, ver, bins)) = current {
        items.push(make_cargo_installed_item(name, ver, bins));
    }
    items
}

fn make_cargo_installed_item(name: String, version: String, bins: Vec<String>) -> PackageItem {
    let summary = if bins.is_empty() {
        "Installed Rust Cargo crate".to_string()
    } else {
        format!("Cargo binary crate (bins: {})", bins.join(", "))
    };
    PackageItem {
        id: name.clone(),
        title: name,
        repo: "crates.io".to_string(),
        version,
        source: PackageSource::Cargo,
        installed: true,
        is_system: false,
        system_reason: None,
        summary,
    }
}

pub fn parse_cargo_search(output: &str) -> Vec<PackageItem> {
    let mut items = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("...") || trimmed.starts_with("note:") {
            continue;
        }
        let Some((left, desc)) = trimmed.split_once('#') else {
            continue;
        };
        let Some((name, ver_raw)) = left.split_once('=') else {
            continue;
        };
        let name = name.trim();
        let version = ver_raw.trim().trim_matches('"').to_string();
        items.push(PackageItem {
            id: name.to_string(),
            title: name.to_string(),
            repo: "crates.io".to_string(),
            version,
            source: PackageSource::Cargo,
            installed: false,
            is_system: false,
            system_reason: None,
            summary: desc.trim().to_string(),
        });
    }
    items
}

pub fn parse_pipx_list(output: &str) -> Vec<PackageItem> {
    let mut items = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("nothing has been") {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        let version = parts.next().unwrap_or("").to_string();
        items.push(PackageItem {
            id: name.to_string(),
            title: name.to_string(),
            repo: "pypi".to_string(),
            version,
            source: PackageSource::Pipx,
            installed: true,
            is_system: false,
            system_reason: None,
            summary: "Python CLI app isolated by pipx".to_string(),
        });
    }
    items
}

pub fn parse_uv_tool_list(output: &str) -> Vec<PackageItem> {
    let mut items = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.starts_with("No tools") {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        let version = parts
            .next()
            .unwrap_or("")
            .trim_start_matches('v')
            .to_string();
        items.push(PackageItem {
            id: name.to_string(),
            title: name.to_string(),
            repo: "pypi".to_string(),
            version,
            source: PackageSource::Uv,
            installed: true,
            is_system: false,
            system_reason: None,
            summary: "Python CLI tool managed by uv".to_string(),
        });
    }
    items
}

fn scan_go_bins() -> Vec<PackageItem> {
    let go_bin = std::env::var_os("GOPATH")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("go")))
        .map(|p| p.join("bin"));

    let Some(dir) = go_bin else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().map(|s| s.to_string_lossy().into_owned()) else {
            continue;
        };
        items.push(PackageItem {
            id: name.clone(),
            title: name,
            repo: "go-bin".to_string(),
            version: "bin".to_string(),
            source: PackageSource::Go,
            installed: true,
            is_system: false,
            system_reason: None,
            summary: format!("Go binary in {}", dir.display()),
        });
    }
    items
}

fn parse_gem_list(output: &str) -> Vec<PackageItem> {
    let mut items = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('*') {
            continue;
        }
        if let Some((name, rest)) = trimmed.split_once(" (") {
            let ver = rest.trim_end_matches(')').trim().to_string();
            items.push(PackageItem {
                id: name.trim().to_string(),
                title: name.trim().to_string(),
                repo: "rubygems".to_string(),
                version: ver,
                source: PackageSource::Gem,
                installed: true,
                is_system: false,
                system_reason: None,
                summary: "Ruby gem package".to_string(),
            });
        }
    }
    items
}

/// Fetches full description and usage information for a selected package.
pub fn fetch_package_details(item: &PackageItem, tools: &EnvironmentTools) -> PackageDetails {
    match item.source {
        PackageSource::Flatpak => fetch_flatpak_details(item),
        PackageSource::Pacman | PackageSource::Aur => fetch_alpm_details(item, tools),
        PackageSource::Npm => fetch_npm_details(item),
        PackageSource::Cargo => fetch_cargo_details(item),
        _ => fetch_generic_ecosystem_details(item),
    }
}

fn fetch_npm_details(item: &PackageItem) -> PackageDetails {
    let mut d = PackageDetails {
        id: item.id.clone(),
        title: item.title.clone(),
        version: item.version.clone(),
        source_label: "npm".to_string(),
        repo: item.repo.clone(),
        description: if item.summary.is_empty() {
            "Node.js package".to_string()
        } else {
            item.summary.clone()
        },
        ..Default::default()
    };

    if let Some(raw) = run_capture("npm", &["view", &item.id, "--json"])
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
    {
        if let Some(desc) = val.get("description").and_then(|v| v.as_str()) {
            d.description = desc.to_string();
        }
        if let Some(hp) = val.get("homepage").and_then(|v| v.as_str()) {
            d.url = hp.to_string();
        }
        if let Some(bin_obj) = val.get("bin").and_then(|v| v.as_object()) {
            d.binaries = bin_obj.keys().cloned().collect();
        } else if let Some(bin_str) = val.get("bin").and_then(|v| v.as_str())
            && !bin_str.is_empty()
        {
            d.binaries = vec![item.id.clone()];
        }
    }

    d.usage_lines = if item.installed {
        let mut lines = Vec::new();
        if let Some(primary) = d.binaries.first() {
            lines.push(format!("Run CLI:     {primary}"));
            lines.push(format!("Help:        {primary} --help"));
        } else {
            lines.push(format!("Run CLI:     {}  (or npx {})", item.id, item.id));
        }
        lines.push(format!("Inspect:     npm list -g {}", item.id));
        lines
    } else {
        vec![
            format!("Install:     npm install -g {}", item.id),
            format!("Try once:    npx {}", item.id),
        ]
    };

    d
}

fn fetch_cargo_details(item: &PackageItem) -> PackageDetails {
    let mut d = PackageDetails {
        id: item.id.clone(),
        title: item.title.clone(),
        version: item.version.clone(),
        source_label: "Cargo".to_string(),
        repo: "crates.io".to_string(),
        description: if item.summary.is_empty() {
            "Rust crate from crates.io".to_string()
        } else {
            item.summary.clone()
        },
        ..Default::default()
    };

    if let Some(info) = run_capture("cargo", &["info", &item.id]) {
        for line in info.lines() {
            if let Some(rest) = line.strip_prefix("description:") {
                d.description = rest.trim().to_string();
            } else if let Some(rest) = line.strip_prefix("homepage:") {
                d.url = rest.trim().to_string();
            } else if let Some(rest) = line.strip_prefix("repository:")
                && d.url.is_empty()
            {
                d.url = rest.trim().to_string();
            }
        }
    }

    d.usage_lines = if item.installed {
        vec![
            format!("Run CLI:     {} --help", item.id),
            format!("Installed:   ~/.cargo/bin/ (managed by cargo)"),
        ]
    } else {
        vec![
            format!("Install:     cargo install {}", item.id),
            format!("Run after:   {} --help", item.id),
        ]
    };

    d
}

fn fetch_generic_ecosystem_details(item: &PackageItem) -> PackageDetails {
    let usage_lines = if item.installed {
        vec![
            format!("Run CLI:     {} --help", item.id),
            format!("Manager:     {} ({})", item.source.label(), item.repo),
        ]
    } else {
        vec![format!("Manager:     {}", item.source.label())]
    };

    PackageDetails {
        id: item.id.clone(),
        title: item.title.clone(),
        version: item.version.clone(),
        source_label: item.source.label().to_string(),
        repo: item.repo.clone(),
        description: if item.summary.is_empty() {
            format!("{} package", item.source.label())
        } else {
            item.summary.clone()
        },
        usage_lines,
        ..Default::default()
    }
}

fn fetch_alpm_details(item: &PackageItem, tools: &EnvironmentTools) -> PackageDetails {
    let raw = if item.installed {
        run_capture("pacman", &["-Qi", &item.id])
    } else if item.source == PackageSource::Pacman {
        run_capture("pacman", &["-Si", &item.id])
    } else if let Some(helper) = &tools.aur_helper {
        run_capture(helper, &["-Si", &item.id])
    } else {
        None
    };

    let mut details = raw
        .as_deref()
        .map(parse_pacman_info)
        .unwrap_or_else(PackageDetails::default);

    if details.id.is_empty() {
        details.id = item.id.clone();
    }
    details.title = item.title.clone();
    if details.version.is_empty() {
        details.version = item.version.clone();
    }
    if details.repo.is_empty() {
        details.repo = item.repo.clone();
    }
    details.source_label = item.source.label().to_string();
    details.is_system = item.is_system;
    details.system_reason = item.system_reason.clone();

    if item.installed {
        details.related_deps = preview_uninstall_targets(item);
        if let Some(files) = run_capture("pacman", &["-Qlq", &item.id]) {
            let (bins, has_desktop) = extract_usage_from_files(&files);
            details.binaries = bins.clone();
            details.usage_lines =
                build_alpm_usage_lines(&item.id, &bins, has_desktop, true, item.source);
        } else {
            details.usage_lines =
                build_alpm_usage_lines(&item.id, &[], false, true, item.source);
        }
    } else {
        details.usage_lines = build_alpm_usage_lines(&item.id, &[], false, false, item.source);
    }

    details
}

fn fetch_flatpak_details(item: &PackageItem) -> PackageDetails {
    let mut details = PackageDetails {
        id: item.id.clone(),
        title: item.title.clone(),
        version: item.version.clone(),
        source_label: "Flatpak".to_string(),
        repo: item.repo.clone(),
        description: if item.summary.is_empty() {
            "Flatpak application".to_string()
        } else {
            item.summary.clone()
        },
        is_system: false,
        system_reason: None,
        ..Default::default()
    };

    if item.installed
        && let Some(info) = run_capture("flatpak", &["info", &item.id])
    {
        for line in info.lines() {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = v.trim();
                match key {
                    "Version" if !val.is_empty() => details.version = val.to_string(),
                    "Origin" if !val.is_empty() => details.repo = val.to_string(),
                    "Installed" if !val.is_empty() => details.size = val.to_string(),
                    "ID" if !val.is_empty() => details.id = val.to_string(),
                    _ => {}
                }
            }
        }
    }

    details.usage_lines = if item.installed {
        vec![
            format!("Run app:     flatpak run {}", item.id),
            format!("Inspect:     flatpak info {}", item.id),
            "GUI:         Available in your desktop application launcher".to_string(),
        ]
    } else {
        vec![
            format!("Install:     flatpak install flathub {}", item.id),
            format!("Then run:    flatpak run {}", item.id),
        ]
    };

    details
}

/// Parses `pacman -Qi` / `pacman -Si` key-value output.
pub fn parse_pacman_info(output: &str) -> PackageDetails {
    let mut details = PackageDetails::default();
    let mut current_key = String::new();

    for line in output.lines() {
        if let Some((k, v)) = line.split_once(':')
            && !line.starts_with(' ')
        {
            current_key = k.trim().to_string();
            assign_pacman_field(&mut details, &current_key, v.trim());
        } else if !current_key.is_empty() {
            let cont = line.trim();
            if !cont.is_empty() {
                append_pacman_field(&mut details, &current_key, cont);
            }
        }
    }
    details
}

fn assign_pacman_field(d: &mut PackageDetails, key: &str, val: &str) {
    match key {
        "Name" => d.id = val.to_string(),
        "Version" => d.version = val.to_string(),
        "Repository" => d.repo = val.to_string(),
        "Description" => d.description = val.to_string(),
        "URL" => d.url = val.to_string(),
        "Installed Size" | "Download Size" if d.size.is_empty() => d.size = val.to_string(),
        "Install Reason" => d.install_reason = val.to_string(),
        "Depends On" => d.depends_on = val.to_string(),
        "Required By" => d.required_by = val.to_string(),
        _ => {}
    }
}

fn append_pacman_field(d: &mut PackageDetails, key: &str, cont: &str) {
    let target = match key {
        "Description" => &mut d.description,
        "Depends On" => &mut d.depends_on,
        "Required By" => &mut d.required_by,
        _ => return,
    };
    if !target.is_empty() {
        target.push(' ');
    }
    target.push_str(cont);
}

/// Extracts executable binary names and whether a `.desktop` file exists from `pacman -Qlq`.
pub fn extract_usage_from_files(files_output: &str) -> (Vec<String>, bool) {
    let mut bins = Vec::new();
    let mut has_desktop = false;

    for line in files_output.lines() {
        let path = line.trim();
        if path.ends_with(".desktop") && path.contains("/applications/") {
            has_desktop = true;
        }
        if let Some(bin) = path
            .strip_prefix("/usr/bin/")
            .or_else(|| path.strip_prefix("/usr/local/bin/"))
            && !bin.is_empty()
            && !bin.ends_with('/')
            && !bins.contains(&bin.to_string())
        {
            bins.push(bin.to_string());
        }
    }
    (bins, has_desktop)
}

fn build_alpm_usage_lines(
    id: &str,
    bins: &[String],
    has_desktop: bool,
    installed: bool,
    source: PackageSource,
) -> Vec<String> {
    if !installed {
        let install_cmd = match source {
            PackageSource::Pacman => format!("sudo pacman -S {id}"),
            PackageSource::Aur => format!("yay -S {id}  (or paru -S {id})"),
            _ => format!("Install {id}"),
        };
        return vec![
            format!("Install:     {install_cmd}"),
            format!("CLI help:    {id} --help  (after installing)"),
            format!("Manual:      man {id}"),
        ];
    }

    let mut lines = Vec::new();
    if let Some(primary) = bins.first() {
        lines.push(format!("Run CLI:     {primary}"));
        lines.push(format!("Help:        {primary} --help"));
        lines.push(format!("Manual:      man {primary}"));
        if bins.len() > 1 {
            let others: Vec<&str> = bins.iter().skip(1).take(4).map(String::as_str).collect();
            let suffix = if bins.len() > 5 { ", ..." } else { "" };
            lines.push(format!("Other bins:  {}{suffix}", others.join(", ")));
        }
    }
    if has_desktop {
        lines.push("GUI:         Launch from your desktop application menu".to_string());
    }
    if lines.is_empty() {
        lines.push(
            "Component:   Library, daemon, or data package (no direct CLI binary)".to_string(),
        );
    }
    lines
}

/// Previews the package and all exclusive dependencies that `pacman -Rns` will remove.
pub fn preview_uninstall_targets(item: &PackageItem) -> Vec<String> {
    match item.source {
        PackageSource::Pacman | PackageSource::Aur => {
            if let Some(out) = run_capture("pacman", &["-Rsp", &item.id]) {
                return parse_pacman_rsp(&out);
            }
            vec![item.id.clone()]
        }
        _ => vec![item.id.clone()],
    }
}

pub fn parse_pacman_rsp(output: &str) -> Vec<String> {
    output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect()
}

/// Groups multiple selected packages by package manager to install them in minimal batch commands.
pub fn build_batch_install_commands(
    items: &[PackageItem],
    tools: &EnvironmentTools,
) -> Vec<(String, Vec<String>)> {
    let mut grouped: BTreeMap<PackageSource, Vec<String>> = BTreeMap::new();
    for item in items {
        if !item.installed {
            grouped
                .entry(item.source)
                .or_default()
                .push(item.id.clone());
        }
    }

    let mut cmds = Vec::new();
    for (source, ids) in grouped {
        match source {
            PackageSource::Pacman => {
                let mut args = vec!["pacman".into(), "-S".into()];
                args.extend(ids);
                cmds.push(("sudo".into(), args));
            }
            PackageSource::Aur => {
                if let Some(helper) = &tools.aur_helper {
                    let mut args = vec!["-S".into()];
                    args.extend(ids);
                    cmds.push((helper.clone(), args));
                }
            }
            PackageSource::Flatpak => {
                let mut args = vec!["install".into()];
                args.extend(ids);
                cmds.push(("flatpak".into(), args));
            }
            PackageSource::Npm => {
                let mut args = vec!["install".into(), "-g".into()];
                args.extend(ids);
                cmds.push(("npm".into(), args));
            }
            PackageSource::Pnpm => {
                let mut args = vec!["add".into(), "-g".into()];
                args.extend(ids);
                cmds.push(("pnpm".into(), args));
            }
            PackageSource::Bun => {
                let mut args = vec!["add".into(), "-g".into()];
                args.extend(ids);
                cmds.push(("bun".into(), args));
            }
            PackageSource::Cargo => {
                let mut args = vec!["install".into()];
                args.extend(ids);
                cmds.push(("cargo".into(), args));
            }
            PackageSource::Pipx => {
                for id in ids {
                    cmds.push(("pipx".into(), vec!["install".into(), id]));
                }
            }
            PackageSource::Uv => {
                for id in ids {
                    cmds.push(("uv".into(), vec!["tool".into(), "install".into(), id]));
                }
            }
            PackageSource::Go => {
                for id in ids {
                    cmds.push(("go".into(), vec!["install".into(), format!("{id}@latest")]));
                }
            }
            PackageSource::Gem => {
                let mut args = vec!["install".into()];
                args.extend(ids);
                cmds.push(("gem".into(), args));
            }
        }
    }
    cmds
}

/// Groups multiple selected packages by package manager to uninstall them with related dependencies.
pub fn build_batch_uninstall_commands(
    items: &[PackageItem],
    tools: &EnvironmentTools,
) -> Vec<(String, Vec<String>)> {
    let mut grouped: BTreeMap<PackageSource, Vec<String>> = BTreeMap::new();
    for item in items {
        if item.installed && !item.is_system {
            grouped
                .entry(item.source)
                .or_default()
                .push(item.id.clone());
        }
    }

    let mut cmds = Vec::new();
    for (source, ids) in grouped {
        match source {
            PackageSource::Pacman => {
                let mut args = vec!["pacman".into(), "-Rns".into()];
                args.extend(ids);
                cmds.push(("sudo".into(), args));
            }
            PackageSource::Aur => {
                if let Some(helper) = &tools.aur_helper {
                    let mut args = vec!["-Rns".into()];
                    args.extend(ids);
                    cmds.push((helper.clone(), args));
                } else {
                    let mut args = vec!["pacman".into(), "-Rns".into()];
                    args.extend(ids);
                    cmds.push(("sudo".into(), args));
                }
            }
            PackageSource::Flatpak => {
                let mut args = vec!["uninstall".into(), "--delete-data".into()];
                args.extend(ids);
                cmds.push(("flatpak".into(), args));
                cmds.push((
                    "flatpak".into(),
                    vec!["uninstall".into(), "--unused".into()],
                ));
            }
            PackageSource::Npm => {
                let mut args = vec!["uninstall".into(), "-g".into()];
                args.extend(ids);
                cmds.push(("npm".into(), args));
            }
            PackageSource::Pnpm => {
                let mut args = vec!["remove".into(), "-g".into()];
                args.extend(ids);
                cmds.push(("pnpm".into(), args));
            }
            PackageSource::Bun => {
                let mut args = vec!["remove".into(), "-g".into()];
                args.extend(ids);
                cmds.push(("bun".into(), args));
            }
            PackageSource::Cargo => {
                let mut args = vec!["uninstall".into()];
                args.extend(ids);
                cmds.push(("cargo".into(), args));
            }
            PackageSource::Pipx => {
                for id in ids {
                    cmds.push(("pipx".into(), vec!["uninstall".into(), id]));
                }
            }
            PackageSource::Uv => {
                for id in ids {
                    cmds.push(("uv".into(), vec!["tool".into(), "uninstall".into(), id]));
                }
            }
            PackageSource::Go => {
                let go_bin = std::env::var_os("GOPATH")
                    .map(PathBuf::from)
                    .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("go")))
                    .map(|p| p.join("bin"));
                if let Some(dir) = go_bin {
                    let mut args = vec!["-f".into()];
                    for id in ids {
                        args.push(dir.join(id).display().to_string());
                    }
                    cmds.push(("rm".into(), args));
                }
            }
            PackageSource::Gem => {
                let mut args = vec!["uninstall".into()];
                args.extend(ids);
                cmds.push(("gem".into(), args));
            }
        }
    }
    cmds
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_tools() -> EnvironmentTools {
        EnvironmentTools {
            has_pacman: true,
            aur_helper: Some("yay".into()),
            has_flatpak: true,
            has_npm: true,
            has_pnpm: false,
            has_bun: false,
            has_cargo: true,
            has_pipx: true,
            has_uv: true,
            has_go: true,
            has_gem: false,
            detected_sources: vec![
                PackageSource::Pacman,
                PackageSource::Aur,
                PackageSource::Flatpak,
                PackageSource::Npm,
                PackageSource::Cargo,
                PackageSource::Pipx,
                PackageSource::Uv,
                PackageSource::Go,
            ],
        }
    }

    #[test]
    fn system_classification_protects_base_core_and_deps() {
        let base: HashSet<String> = ["filesystem".into(), "bash".into()].into_iter().collect();
        let explicit: HashSet<String> = ["neovim".into(), "bash".into()].into_iter().collect();

        let (is_sys, _) = classify_system_package("bash", PackageSource::Pacman, &base, &explicit);
        assert!(is_sys);

        let (is_sys, _) =
            classify_system_package("linux-cachyos", PackageSource::Pacman, &base, &explicit);
        assert!(is_sys);

        let (is_sys, _) =
            classify_system_package("tree-sitter", PackageSource::Pacman, &base, &explicit);
        assert!(is_sys);

        let (is_sys, reason) =
            classify_system_package("neovim", PackageSource::Pacman, &base, &explicit);
        assert!(!is_sys);
        assert!(reason.is_none());

        let (is_sys, _) =
            classify_system_package("gentle-pi", PackageSource::Npm, &base, &explicit);
        assert!(!is_sys);
    }

    #[test]
    fn parses_npm_ls_and_search_json() {
        let ls_json = r#"{"dependencies":{"gentle-pi":{"version":"5.4.0"}}}"#;
        let ls = parse_npm_ls_json(ls_json, PackageSource::Npm, "npm-global");
        assert_eq!(ls.len(), 1);
        assert_eq!(ls[0].id, "gentle-pi");
        assert_eq!(ls[0].version, "5.4.0");
        assert!(ls[0].installed);

        let search_json =
            r#"[{"name":"prettier","version":"3.10.3","description":"Code formatter"}]"#;
        let search = parse_npm_search_json(search_json);
        assert_eq!(search.len(), 1);
        assert_eq!(search[0].id, "prettier");
        assert_eq!(search[0].summary, "Code formatter");
        assert!(!search[0].installed);
    }

    #[test]
    fn parses_cargo_install_list_and_search() {
        let list_out = "ripgrep v14.1.1:\n    rg\nbat v0.24.0:\n    bat\n";
        let installed = parse_cargo_install_list(list_out);
        assert_eq!(installed.len(), 2);
        assert_eq!(installed[0].id, "ripgrep");
        assert_eq!(installed[0].version, "14.1.1");
        assert!(installed[0].summary.contains("rg"));

        let search_out = "ripgrep = \"16.0.0\"       # Fast search tool\n";
        let search = parse_cargo_search(search_out);
        assert_eq!(search.len(), 1);
        assert_eq!(search[0].id, "ripgrep");
        assert_eq!(search[0].version, "16.0.0");
        assert_eq!(search[0].summary, "Fast search tool");
    }

    #[test]
    fn parses_pipx_and_uv_tool_lists() {
        let pipx = parse_pipx_list("black 24.8.0\nhttpie 3.2.3\n");
        assert_eq!(pipx.len(), 2);
        assert_eq!(pipx[0].id, "black");

        let uv = parse_uv_tool_list("ruff v0.8.0\n- ruff\n");
        assert_eq!(uv.len(), 1);
        assert_eq!(uv[0].id, "ruff");
        assert_eq!(uv[0].version, "0.8.0");
    }

    #[test]
    fn groups_batch_install_and_uninstall_commands_by_manager() {
        let tools = test_tools();
        let to_install = vec![
            PackageItem {
                id: "ripgrep".into(),
                title: "ripgrep".into(),
                repo: "extra".into(),
                version: "14".into(),
                source: PackageSource::Pacman,
                installed: false,
                is_system: false,
                system_reason: None,
                summary: String::new(),
            },
            PackageItem {
                id: "fd".into(),
                title: "fd".into(),
                repo: "extra".into(),
                version: "10".into(),
                source: PackageSource::Pacman,
                installed: false,
                is_system: false,
                system_reason: None,
                summary: String::new(),
            },
            PackageItem {
                id: "prettier".into(),
                title: "prettier".into(),
                repo: "npmjs".into(),
                version: "3".into(),
                source: PackageSource::Npm,
                installed: false,
                is_system: false,
                system_reason: None,
                summary: String::new(),
            },
        ];

        let cmds = build_batch_install_commands(&to_install, &tools);
        assert_eq!(cmds.len(), 2);
        assert_eq!(cmds[0].0, "sudo");
        assert_eq!(cmds[0].1, vec!["pacman", "-S", "ripgrep", "fd"]);
        assert_eq!(cmds[1].0, "npm");
        assert_eq!(cmds[1].1, vec!["install", "-g", "prettier"]);

        let to_remove: Vec<PackageItem> = to_install
            .into_iter()
            .map(|mut p| {
                p.installed = true;
                p
            })
            .collect();
        let u_cmds = build_batch_uninstall_commands(&to_remove, &tools);
        assert_eq!(u_cmds[0].1, vec!["pacman", "-Rns", "ripgrep", "fd"]);
        assert_eq!(u_cmds[1].1, vec!["uninstall", "-g", "prettier"]);
    }
}
