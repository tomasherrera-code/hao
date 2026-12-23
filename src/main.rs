mod app;
mod cleaner;
mod pkg;
mod theme;
mod ui;

use std::collections::{HashMap, HashSet};
use std::io::{self, Write};
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use app::{App, AppMode, ModalState};
use cleaner::{
    CacheEntry, CleanReport, clean_user_entries, format_bytes, measure_path, scan_all_caches,
};
use pkg::{
    EnvironmentTools, PackageDetails, PackageItem, PackageSource, build_batch_install_commands,
    build_batch_uninstall_commands, fetch_package_details, load_available_packages,
    load_installed_packages, preview_uninstall_targets, search_online_packages,
};

enum BgMessage {
    ToolsDetected(EnvironmentTools),
    InstalledLoaded(Vec<PackageItem>),
    AvailableLoaded(Vec<PackageItem>),
    OnlineSearchLoaded(String, Vec<PackageItem>),
    CachesLoaded(Vec<CacheEntry>),
    DetailsLoaded(PackageSource, String, PackageDetails),
}

enum PendingAction {
    Commands(Vec<(String, Vec<String>)>),
    CleanCaches(Vec<CacheEntry>),
}

fn main() -> io::Result<()> {
    let tools = EnvironmentTools::detect();
    let mut app = App::new(tools);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = run_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        eprintln!("hao error: {err}");
    }
    Ok(())
}

fn spawn_package_scan(tx: mpsc::Sender<BgMessage>) {
    thread::spawn(move || {
        let tools = EnvironmentTools::detect();
        let _ = tx.send(BgMessage::ToolsDetected(tools.clone()));

        let installed = load_installed_packages(&tools);
        let mut installed_map = HashMap::new();
        for item in &installed {
            installed_map.insert(
                (item.source, item.id.clone()),
                (item.is_system, item.system_reason.clone()),
            );
        }
        let _ = tx.send(BgMessage::InstalledLoaded(installed));

        let available = load_available_packages(&tools, &installed_map);
        let _ = tx.send(BgMessage::AvailableLoaded(available));
    });
}

fn spawn_cache_scan(tx: mpsc::Sender<BgMessage>) {
    thread::spawn(move || {
        let caches = scan_all_caches();
        let _ = tx.send(BgMessage::CachesLoaded(caches));
    });
}

fn maybe_spawn_online_search(app: &mut App, tx: &mpsc::Sender<BgMessage>) {
    if app.mode != AppMode::Install {
        return;
    }
    let query = app.search_query.trim().to_string();
    if query.len() < 2 {
        app.online_packages.clear();
        app.last_online_query.clear();
        app.refilter();
        return;
    }
    let filter = app.source_filter;
    let should_query = match filter {
        None => app.tools.has_npm || app.tools.has_cargo,
        Some(src) => src.supports_live_search(),
    };
    if !should_query {
        return;
    }
    let cache_tag = format!("{query}::{filter:?}");
    if app.last_online_query == cache_tag && !app.loading_online {
        return;
    }
    app.last_online_query = cache_tag;
    app.loading_online = true;

    let tools = app.tools.clone();
    let installed_keys: HashSet<(PackageSource, String)> = app
        .installed_packages
        .iter()
        .map(|p| (p.source, p.id.clone()))
        .collect();
    let tx_clone = tx.clone();

    thread::spawn(move || {
        let results = search_online_packages(&query, filter, &tools, &installed_keys);
        let _ = tx_clone.send(BgMessage::OnlineSearchLoaded(query, results));
    });
}

fn maybe_request_details(app: &mut App, tx: &mpsc::Sender<BgMessage>) {
    if app.mode == AppMode::Cleaner {
        return;
    }
    let Some(item) = app.selected_item().cloned() else {
        return;
    };
    let key = (item.source, item.id.clone());
    if app.details_cache.contains_key(&key) || app.loading_detail_key.as_ref() == Some(&key) {
        return;
    }
    app.loading_detail_key = Some(key);
    let tools = app.tools.clone();
    let tx_clone = tx.clone();
    thread::spawn(move || {
        let details = fetch_package_details(&item, &tools);
        let _ = tx_clone.send(BgMessage::DetailsLoaded(item.source, item.id, details));
    });
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    let (tx, rx) = mpsc::channel::<BgMessage>();
    spawn_package_scan(tx.clone());
    spawn_cache_scan(tx.clone());

    loop {
        while let Ok(msg) = rx.try_recv() {
            match msg {
                BgMessage::ToolsDetected(tools) => {
                    app.tools = tools;
                    if let Some(cur) = app.source_filter
                        && !app.tools.detected_sources.contains(&cur)
                    {
                        app.source_filter = None;
                    }
                }
                BgMessage::InstalledLoaded(items) => {
                    app.installed_packages = items;
                    app.loading_installed = false;
                    app.refilter();
                }
                BgMessage::AvailableLoaded(items) => {
                    app.available_packages = items;
                    app.loading_available = false;
                    app.refilter();
                }
                BgMessage::OnlineSearchLoaded(query, items) => {
                    if app.search_query.trim() == query {
                        app.online_packages = items;
                        app.loading_online = false;
                        app.refilter();
                    }
                }
                BgMessage::CachesLoaded(entries) => {
                    app.cache_entries = entries;
                    app.loading_caches = false;
                    app.refilter();
                }
                BgMessage::DetailsLoaded(source, id, details) => {
                    let key = (source, id);
                    if app.loading_detail_key.as_ref() == Some(&key) {
                        app.loading_detail_key = None;
                    }
                    app.details_cache.insert(key, details);
                }
            }
        }

        maybe_request_details(app, &tx);
        terminal.draw(|f| ui::render(f, app))?;

        if app.should_quit {
            break;
        }

        if event::poll(Duration::from_millis(60))?
            && let Event::Key(key) = event::read()?
        {
            if let Some(action) = handle_key(app, key, &tx) {
                match action {
                    PendingAction::Commands(cmds) => {
                        execute_interactive_commands(terminal, &cmds)?;
                        app.selected_pkg_keys.clear();
                        app.details_cache.clear();
                        app.loading_installed = true;
                        app.loading_available = true;
                        app.loading_caches = true;
                        app.status_notice = Some("Refreshed after operation".to_string());
                        spawn_package_scan(tx.clone());
                        spawn_cache_scan(tx.clone());
                    }
                    PendingAction::CleanCaches(entries) => {
                        let report = perform_cache_cleanup(terminal, &entries)?;
                        app.status_notice = Some(format!(
                            "Cleaned {} ({} item(s))",
                            format_bytes(report.freed_bytes),
                            report.cleaned_items
                        ));
                        app.last_clean_report = Some(report);
                        app.loading_caches = true;
                        spawn_cache_scan(tx.clone());
                    }
                }
            }
        }
    }

    Ok(())
}

fn handle_key(
    app: &mut App,
    key: KeyEvent,
    tx: &mpsc::Sender<BgMessage>,
) -> Option<PendingAction> {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        app.should_quit = true;
        return None;
    }

    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('f') {
        app.modal = None;
        app.search_active = true;
        return None;
    }

    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('u') {
        app.search_query.clear();
        app.online_packages.clear();
        app.last_online_query.clear();
        app.selected = 0;
        app.cache_selected = 0;
        app.refilter();
        return None;
    }

    if let Some(modal) = app.modal.clone() {
        return handle_modal_key(app, key, modal);
    }

    if app.search_active {
        match key.code {
            KeyCode::Esc => {
                app.search_active = false;
            }
            KeyCode::Enter => {
                app.search_active = false;
                maybe_spawn_online_search(app, tx);
            }
            KeyCode::Backspace => {
                app.search_query.pop();
                app.selected = 0;
                app.cache_selected = 0;
                if app.search_query.trim().len() < 2 {
                    app.online_packages.clear();
                    app.last_online_query.clear();
                }
                app.refilter();
            }
            KeyCode::Char(c) => {
                app.search_query.push(c);
                app.selected = 0;
                app.cache_selected = 0;
                app.refilter();
            }
            _ => {}
        }
        return None;
    }

    app.status_notice = None;

    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Tab => {
            app.cycle_mode();
            maybe_spawn_online_search(app, tx);
        }
        KeyCode::Char('c') => app.set_mode(AppMode::Cleaner),
        KeyCode::Char('s') if app.mode != AppMode::Cleaner => {
            app.cycle_source(true);
            maybe_spawn_online_search(app, tx);
        }
        KeyCode::Char('S') if app.mode != AppMode::Cleaner => {
            app.cycle_source(false);
            maybe_spawn_online_search(app, tx);
        }
        KeyCode::Char(d @ '0'..='9') if app.mode != AppMode::Cleaner => {
            let idx = (d as u8 - b'0') as usize;
            app.select_source_shortcut(idx);
            maybe_spawn_online_search(app, tx);
        }
        KeyCode::Char('t') => app.cycle_theme(),
        KeyCode::Char('u') if app.mode == AppMode::Uninstall => app.toggle_removable_filter(),
        KeyCode::Char('/') => app.search_active = true,
        KeyCode::Char('x') if app.mode != AppMode::Cleaner => app.clear_pkg_selections(),
        KeyCode::Esc => {
            if !app.selected_pkg_keys.is_empty() && app.mode != AppMode::Cleaner {
                app.clear_pkg_selections();
            } else if !app.search_query.is_empty() {
                app.search_query.clear();
                app.online_packages.clear();
                app.last_online_query.clear();
                app.selected = 0;
                app.cache_selected = 0;
                app.refilter();
            }
        }
        KeyCode::Char(' ') => {
            if app.mode == AppMode::Cleaner {
                app.toggle_current_cache_selection();
            } else {
                app.toggle_current_pkg_selection();
            }
        }
        KeyCode::Char('a') if app.mode == AppMode::Cleaner => app.toggle_all_user_caches(),
        KeyCode::Char('r') => {
            app.details_cache.clear();
            app.loading_installed = true;
            app.loading_available = true;
            app.loading_caches = true;
            app.status_notice = Some("Rescanning managers, packages & caches...".to_string());
            spawn_package_scan(tx.clone());
            spawn_cache_scan(tx.clone());
            maybe_spawn_online_search(app, tx);
        }
        KeyCode::Down | KeyCode::Char('j') => app.move_selection(1),
        KeyCode::Up | KeyCode::Char('k') => app.move_selection(-1),
        KeyCode::PageDown => app.move_selection(15),
        KeyCode::PageUp => app.move_selection(-15),
        KeyCode::Char('g') | KeyCode::Home => app.jump_top(),
        KeyCode::Char('G') | KeyCode::End => app.jump_bottom(),
        KeyCode::Enter => open_action_modal(app),
        _ => {}
    }

    None
}

fn format_cmds_preview(cmds: &[(String, Vec<String>)]) -> String {
    cmds.iter()
        .map(|(b, a)| format!("{b} {}", a.join(" ")))
        .collect::<Vec<_>>()
        .join(" && ")
}

fn open_action_modal(app: &mut App) {
    if app.mode == AppMode::Cleaner {
        let targets = app.selected_cache_targets();
        if targets.is_empty() {
            app.status_notice = Some("No cache items selected".to_string());
            return;
        }
        let total_bytes: u64 = targets.iter().map(|e| e.size_bytes).sum();
        app.modal = Some(ModalState::ConfirmClean {
            entries: targets,
            total_bytes,
        });
        return;
    }

    let targets = app.action_target_items();
    if targets.is_empty() {
        return;
    }

    match app.mode {
        AppMode::Install => {
            let installable: Vec<PackageItem> =
                targets.into_iter().filter(|p| !p.installed).collect();
            if installable.is_empty() {
                app.status_notice = Some("Selected package(s) are already installed".to_string());
                return;
            }
            let cmds = build_batch_install_commands(&installable, &app.tools);
            if cmds.is_empty() {
                app.status_notice =
                    Some("Required package manager helper is not available".to_string());
                return;
            }
            let cmd_preview = format_cmds_preview(&cmds);
            app.modal = Some(ModalState::ConfirmInstall {
                items: installable,
                cmd_preview,
            });
        }
        AppMode::Uninstall => {
            if targets.len() == 1 && targets[0].is_system {
                let item = targets[0].clone();
                let reason = item
                    .system_reason
                    .clone()
                    .unwrap_or_else(|| "Critical system package".to_string());
                app.modal = Some(ModalState::ProtectedSystem { item, reason });
                return;
            }
            let removable: Vec<PackageItem> =
                targets.into_iter().filter(|p| !p.is_system).collect();
            if removable.is_empty() {
                app.status_notice = Some("No removable packages selected".to_string());
                return;
            }
            let cmds = build_batch_uninstall_commands(&removable, &app.tools);
            let cmd_preview = format_cmds_preview(&cmds);

            let related_targets = if removable.len() == 1 {
                let item = &removable[0];
                if let Some(d) = app.details_cache.get(&(item.source, item.id.clone()))
                    && !d.related_deps.is_empty()
                {
                    d.related_deps.clone()
                } else {
                    preview_uninstall_targets(item)
                }
            } else {
                Vec::new()
            };

            app.modal = Some(ModalState::ConfirmUninstall {
                items: removable,
                cmd_preview,
                related_targets,
            });
        }
        AppMode::Cleaner => {}
    }
}

fn handle_modal_key(
    app: &mut App,
    key: KeyEvent,
    modal: ModalState,
) -> Option<PendingAction> {
    match key.code {
        KeyCode::Esc => {
            app.modal = None;
            None
        }
        KeyCode::Enter => {
            app.modal = None;
            match modal {
                ModalState::ConfirmInstall { items, .. } => {
                    let cmds = build_batch_install_commands(&items, &app.tools);
                    if cmds.is_empty() {
                        None
                    } else {
                        Some(PendingAction::Commands(cmds))
                    }
                }
                ModalState::ConfirmUninstall { items, .. } => {
                    let cmds = build_batch_uninstall_commands(&items, &app.tools);
                    if cmds.is_empty() {
                        None
                    } else {
                        Some(PendingAction::Commands(cmds))
                    }
                }
                ModalState::ProtectedSystem { .. } => None,
                ModalState::ConfirmClean { entries, .. } => {
                    Some(PendingAction::CleanCaches(entries))
                }
            }
        }
        _ => None,
    }
}

fn perform_cache_cleanup(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    entries: &[CacheEntry],
) -> io::Result<CleanReport> {
    let mut report = clean_user_entries(entries);

    let sudo_entries: Vec<&CacheEntry> = entries
        .iter()
        .filter(|e| e.requires_sudo && e.sudo_command.is_some())
        .collect();

    if !sudo_entries.is_empty() {
        let mut cmds = Vec::new();
        let mut before_by_path: HashMap<std::path::PathBuf, u64> = HashMap::new();
        for entry in &sudo_entries {
            before_by_path
                .entry(entry.path.clone())
                .or_insert_with(|| measure_path(&entry.path).0);
            if let Some(cmd) = &entry.sudo_command {
                cmds.push(cmd.clone());
            }
        }

        execute_interactive_commands(terminal, &cmds)?;

        for (path, before) in before_by_path {
            let (after, _) = measure_path(&path);
            report.freed_bytes = report.freed_bytes.saturating_add(before.saturating_sub(after));
        }
        report.cleaned_items += sudo_entries.len();
    }

    Ok(report)
}

fn execute_interactive_commands(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    cmds: &[(String, Vec<String>)],
) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    for (bin, args) in cmds {
        println!("Running: {bin} {}\n", args.join(" "));
        let status = Command::new(bin).args(args).status();

        match status {
            Ok(s) if s.success() => println!("\nCommand completed successfully."),
            Ok(s) => println!("\nCommand exited with status: {s}"),
            Err(e) => println!("\nFailed to start command: {e}"),
        }
        println!();
    }

    print!("Press Enter to return to hao...");
    io::stdout().flush()?;
    let mut buf = String::new();
    let _ = io::stdin().read_line(&mut buf);

    enable_raw_mode()?;
    execute!(terminal.backend_mut(), EnterAlternateScreen)?;
    terminal.clear()?;
    Ok(())
}
