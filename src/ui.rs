use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};

use crate::app::{App, AppMode, ModalState};
use crate::cleaner::{CacheEntry, format_bytes};
use crate::pkg::PackageItem;

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let theme = app.theme;

    frame.render_widget(
        Block::default().style(Style::default().bg(theme.bg).fg(theme.text)),
        area,
    );

    let show_pm_bar = app.mode != AppMode::Cleaner;
    let constraints = if show_pm_bar {
        vec![
            Constraint::Length(1), // Top bar
            Constraint::Length(1), // Package manager filter bar
            Constraint::Length(1), // Search bar
            Constraint::Length(1), // Thin separator
            Constraint::Min(5),    // Main 2-pane area
            Constraint::Length(1), // Bottom status bar
        ]
    } else {
        vec![
            Constraint::Length(1), // Top bar
            Constraint::Length(1), // Search bar
            Constraint::Length(1), // Thin separator
            Constraint::Min(5),    // Main 2-pane area
            Constraint::Length(1), // Bottom status bar
        ]
    };

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(area);

    render_top_bar(frame, app, root[0]);
    if show_pm_bar {
        render_pm_filter_bar(frame, app, root[1]);
        render_search_bar(frame, app, root[2]);
        render_h_rule(frame, app, root[3]);
        render_main_panes(frame, app, root[4]);
        render_status_bar(frame, app, root[5]);
    } else {
        render_search_bar(frame, app, root[1]);
        render_h_rule(frame, app, root[2]);
        render_main_panes(frame, app, root[3]);
        render_status_bar(frame, app, root[4]);
    }

    if let Some(modal) = &app.modal {
        render_modal(frame, app, modal);
    }
}

fn render_top_bar(frame: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;

    let tab_style = |active: bool| {
        if active {
            Style::default()
                .fg(t.bg)
                .bg(t.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(t.text_muted).bg(t.surface)
        }
    };

    let mut left_spans = vec![
        Span::styled(
            " hao ",
            Style::default()
                .fg(t.accent)
                .bg(t.surface)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(t.border).bg(t.surface)),
        Span::styled(" Install ", tab_style(app.mode == AppMode::Install)),
        Span::styled(" ", Style::default().bg(t.surface)),
        Span::styled(" Uninstall ", tab_style(app.mode == AppMode::Uninstall)),
        Span::styled(" ", Style::default().bg(t.surface)),
        Span::styled(" Cache Cleaner ", tab_style(app.mode == AppMode::Cleaner)),
    ];

    if app.mode == AppMode::Uninstall && app.only_removable {
        left_spans.push(Span::styled(" │ ", Style::default().fg(t.border).bg(t.surface)));
        left_spans.push(Span::styled(
            "Removable only",
            Style::default().fg(t.accent).bg(t.surface),
        ));
    }

    if !app.selected_pkg_keys.is_empty() && app.mode != AppMode::Cleaner {
        left_spans.push(Span::styled(" │ ", Style::default().fg(t.border).bg(t.surface)));
        left_spans.push(Span::styled(
            format!("{} queued", app.selected_pkg_keys.len()),
            Style::default()
                .fg(t.accent)
                .bg(t.surface)
                .add_modifier(Modifier::BOLD),
        ));
    }

    let right_text = format!(" Theme: {} ", app.theme_id.label());
    let right_len = right_text.chars().count() as u16;
    let left_len: u16 = left_spans
        .iter()
        .map(|s| s.content.chars().count() as u16)
        .sum();
    let pad = area.width.saturating_sub(left_len + right_len);

    left_spans.push(Span::styled(
        " ".repeat(pad as usize),
        Style::default().bg(t.surface),
    ));
    left_spans.push(Span::styled(
        right_text,
        Style::default()
            .fg(t.accent)
            .bg(t.surface)
            .add_modifier(Modifier::BOLD),
    ));

    frame.render_widget(Paragraph::new(Line::from(left_spans)), area);
}

fn render_pm_filter_bar(frame: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;
    let mut spans = vec![Span::styled(
        " PM [s/0-9]: ",
        Style::default().fg(t.text_muted).bg(t.bg),
    )];

    let pill_style = |active: bool| {
        if active {
            Style::default()
                .fg(t.accent)
                .bg(t.selection_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(t.text_muted).bg(t.bg)
        }
    };

    spans.push(Span::styled(" 0:All ", pill_style(app.source_filter.is_none())));

    for (i, &src) in app.tools.detected_sources.iter().enumerate() {
        let active = app.source_filter == Some(src);
        let label = if i < 9 {
            format!(" {}:{} ", i + 1, src.label())
        } else {
            format!(" {} ", src.label())
        };
        spans.push(Span::styled(label, pill_style(active)));
    }

    let used: u16 = spans.iter().map(|s| s.content.chars().count() as u16).sum();
    if area.width > used {
        spans.push(Span::styled(
            " ".repeat((area.width - used) as usize),
            Style::default().bg(t.bg),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_search_bar(frame: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;
    let prompt_style = if app.search_active {
        Style::default().fg(t.accent).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(t.accent_dim)
    };

    let match_count = if app.mode == AppMode::Cleaner {
        app.filtered_cache_indices.len()
    } else {
        app.filtered_refs.len()
    };

    let placeholder = match app.mode {
        AppMode::Cleaner => "Type / or Ctrl+F to search program caches...",
        AppMode::Install => "Type / or Ctrl+F to search (Enter queries npm & Cargo live)...",
        AppMode::Uninstall => "Type / or Ctrl+F to filter installed packages...",
    };

    let mut left_spans = vec![Span::styled(" Search (/): ", prompt_style)];
    if app.search_query.is_empty() && !app.search_active {
        left_spans.push(Span::styled(placeholder, Style::default().fg(t.text_muted)));
    } else {
        left_spans.push(Span::styled(
            app.search_query.as_str(),
            Style::default().fg(t.text).add_modifier(Modifier::BOLD),
        ));
        if app.search_active {
            left_spans.push(Span::styled("▏", Style::default().fg(t.accent)));
        }
    }

    let right_text = if app.loading_online {
        " searching registries… ".to_string()
    } else if !app.search_query.is_empty() {
        format!(" {match_count} matches · Ctrl+U clear ")
    } else {
        format!(" {match_count} items ")
    };

    let left_len: u16 = left_spans
        .iter()
        .map(|s| s.content.chars().count() as u16)
        .sum();
    let right_len = right_text.chars().count() as u16;
    let pad = area.width.saturating_sub(left_len + right_len);

    left_spans.push(Span::raw(" ".repeat(pad as usize)));
    left_spans.push(Span::styled(right_text, Style::default().fg(t.text_muted)));

    frame.render_widget(
        Paragraph::new(Line::from(left_spans)).style(Style::default().bg(t.bg)),
        area,
    );
}

fn render_h_rule(frame: &mut Frame, app: &App, area: Rect) {
    let line = "─".repeat(area.width as usize);
    frame.render_widget(
        Paragraph::new(line).style(Style::default().fg(app.theme.border).bg(app.theme.bg)),
        area,
    );
}

fn render_main_panes(frame: &mut Frame, app: &App, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(45),
            Constraint::Length(1),
            Constraint::Percentage(55),
        ])
        .split(area);

    if app.mode == AppMode::Cleaner {
        render_cache_list(frame, app, cols[0]);
    } else {
        render_package_list(frame, app, cols[0]);
    }

    let v_line: Vec<Line> = (0..cols[1].height)
        .map(|_| Line::from(Span::styled("│", Style::default().fg(app.theme.border))))
        .collect();
    frame.render_widget(
        Paragraph::new(v_line).style(Style::default().bg(app.theme.bg)),
        cols[1],
    );

    if app.mode == AppMode::Cleaner {
        render_cache_details_pane(frame, app, cols[2]);
    } else {
        render_details_pane(frame, app, cols[2]);
    }
}

fn render_package_list(frame: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;

    if app.filtered_refs.is_empty() {
        let msg = if app.loading_installed || app.loading_available || app.loading_online {
            " Loading packages..."
        } else if app.mode == AppMode::Install
            && app.source_filter.is_some_and(|s| s.supports_live_search())
            && app.search_query.trim().len() < 2
        {
            " Press / to type a package name and Enter to search this registry live."
        } else {
            " No packages match current filter."
        };
        frame.render_widget(
            Paragraph::new(msg)
                .style(Style::default().fg(t.text_muted).bg(t.bg))
                .wrap(Wrap { trim: false }),
            area,
        );
        return;
    }

    let inner_width = area.width as usize;
    let list_items: Vec<ListItem> = app
        .filtered_refs
        .iter()
        .enumerate()
        .filter_map(|(vis_idx, &r)| {
            app.item_at_ref(r)
                .map(|item| build_list_row(item, app, inner_width, vis_idx == app.selected))
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(app.selected));

    let list = List::new(list_items)
        .style(Style::default().bg(t.bg))
        .highlight_style(Style::default().bg(t.selection_bg));

    frame.render_stateful_widget(list, area, &mut state);
}

fn build_list_row<'a>(
    item: &PackageItem,
    app: &App,
    width: usize,
    is_cursor: bool,
) -> ListItem<'a> {
    let t = app.theme;
    let checked = app.is_pkg_checked(item);
    let row_bg = if is_cursor { t.selection_bg } else { t.bg };

    let cursor_glyph = if is_cursor { "▎" } else { " " };
    let cursor_color = if is_cursor { t.selection_bar } else { t.bg };

    // Color & state glyphs:
    // - Checked with Space: [x] in bold theme accent
    // - System packages: RED (■ + SYS)
    // - Removable packages: active theme color (●)
    // - Uninstalled available packages: normal text color (○)
    let (status_glyph, glyph_color, name_color, role_tag) = if checked {
        ("[x]", t.accent, t.accent, "")
    } else if item.is_system {
        (" ■ ", t.system_red, t.system_red, "SYS")
    } else if item.installed {
        (" ● ", t.accent, t.accent, "")
    } else {
        (" ○ ", t.text_muted, t.text, "")
    };

    let src_tag = item.source.short_tag();
    let right_badge = if role_tag.is_empty() {
        format!(" {src_tag} ")
    } else {
        format!(" {role_tag} {src_tag} ")
    };

    let prefix_len = cursor_glyph.chars().count() + status_glyph.chars().count() + 1;
    let reserved = prefix_len + right_badge.chars().count();
    let max_name = width.saturating_sub(reserved).max(4);
    let display_name = truncate_ellipsis(&item.title, max_name);
    let name_len = display_name.chars().count();
    let gap = width.saturating_sub(reserved + name_len);

    let mut name_mod = Modifier::empty();
    if checked || is_cursor || (item.installed && !item.is_system) {
        name_mod |= Modifier::BOLD;
    }

    let mut spans = vec![
        Span::styled(cursor_glyph, Style::default().fg(cursor_color).bg(row_bg)),
        Span::styled(
            format!("{status_glyph} "),
            Style::default().fg(glyph_color).bg(row_bg),
        ),
        Span::styled(
            display_name,
            Style::default()
                .fg(name_color)
                .bg(row_bg)
                .add_modifier(name_mod),
        ),
        Span::styled(" ".repeat(gap), Style::default().bg(row_bg)),
    ];

    if !role_tag.is_empty() {
        spans.push(Span::styled(
            format!(" {role_tag}"),
            Style::default()
                .fg(t.system_red)
                .bg(row_bg)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!(" {src_tag} "),
            Style::default().fg(t.text_muted).bg(row_bg),
        ));
    } else {
        spans.push(Span::styled(
            right_badge,
            Style::default().fg(t.text_muted).bg(row_bg),
        ));
    }

    ListItem::new(Line::from(spans)).style(Style::default().bg(row_bg))
}

fn render_cache_list(frame: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;

    if app.filtered_cache_indices.is_empty() {
        let msg = if app.loading_caches {
            " Scanning program caches..."
        } else {
            " No junk caches found matching current filter."
        };
        frame.render_widget(
            Paragraph::new(msg).style(Style::default().fg(t.text_muted).bg(t.bg)),
            area,
        );
        return;
    }

    let inner_width = area.width as usize;
    let items: Vec<ListItem> = app
        .filtered_cache_indices
        .iter()
        .enumerate()
        .filter_map(|(vis_idx, &idx)| {
            app.cache_entries
                .get(idx)
                .map(|entry| build_cache_row(entry, app, inner_width, vis_idx == app.cache_selected))
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(app.cache_selected));

    let list = List::new(items)
        .style(Style::default().bg(t.bg))
        .highlight_style(Style::default().bg(t.selection_bg));

    frame.render_stateful_widget(list, area, &mut state);
}

fn build_cache_row<'a>(
    entry: &CacheEntry,
    app: &App,
    width: usize,
    is_cursor: bool,
) -> ListItem<'a> {
    let t = app.theme;
    let row_bg = if is_cursor { t.selection_bg } else { t.bg };
    let cursor_glyph = if is_cursor { "▎" } else { " " };
    let cursor_color = if is_cursor { t.selection_bar } else { t.bg };

    let check = if entry.selected { "[x]" } else { "[ ]" };
    let size_str = format_bytes(entry.size_bytes);
    let tag = entry.category.short_tag();
    let root_mark = if entry.requires_sudo { " ROOT" } else { "" };

    let left_prefix = format!("{check} ");
    let right_suffix = format!(" {size_str}{root_mark} {tag} ");
    let reserved = 1 + left_prefix.chars().count() + right_suffix.chars().count();
    let max_name = width.saturating_sub(reserved).max(4);
    let display_name = truncate_ellipsis(&entry.name, max_name);
    let gap = width.saturating_sub(reserved + display_name.chars().count());

    let name_color = if entry.selected { t.accent } else { t.text };
    let check_color = if entry.selected {
        t.accent
    } else {
        t.text_muted
    };

    let mut spans = vec![
        Span::styled(cursor_glyph, Style::default().fg(cursor_color).bg(row_bg)),
        Span::styled(left_prefix, Style::default().fg(check_color).bg(row_bg)),
        Span::styled(
            display_name,
            Style::default()
                .fg(name_color)
                .bg(row_bg)
                .add_modifier(if entry.selected || is_cursor {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        ),
        Span::styled(" ".repeat(gap), Style::default().bg(row_bg)),
        Span::styled(
            format!(" {size_str}"),
            Style::default()
                .fg(if entry.selected { t.accent } else { t.text })
                .bg(row_bg),
        ),
    ];

    if entry.requires_sudo {
        spans.push(Span::styled(
            " ROOT",
            Style::default().fg(t.system_red).bg(row_bg),
        ));
    }
    spans.push(Span::styled(
        format!(" {tag} "),
        Style::default().fg(t.text_muted).bg(row_bg),
    ));

    ListItem::new(Line::from(spans)).style(Style::default().bg(row_bg))
}

fn render_cache_details_pane(frame: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;
    let padded = Rect {
        x: area.x.saturating_add(1),
        y: area.y,
        width: area.width.saturating_sub(2),
        height: area.height,
    };

    let (total_bytes, selected_bytes, selected_count) = app.cache_totals();
    let mut lines: Vec<Line> = Vec::new();

    if let Some(entry) = app.selected_cache_entry() {
        let title_color = if entry.selected { t.accent } else { t.text };
        lines.push(Line::from(vec![
            Span::styled(
                entry.name.clone(),
                Style::default()
                    .fg(title_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                format!(
                    " {} · {} files ",
                    format_bytes(entry.size_bytes),
                    entry.file_count
                ),
                Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
            ),
        ]));
        lines.push(Line::from(Span::styled(
            format!(
                "{}  ·  {}",
                entry.category.label(),
                if entry.requires_sudo {
                    "Requires sudo"
                } else {
                    "User cache (instant clean)"
                }
            ),
            Style::default().fg(t.text_muted),
        )));
        lines.push(Line::from(Span::styled(
            "─".repeat(padded.width.min(60) as usize),
            Style::default().fg(t.border),
        )));
        lines.push(Line::raw(""));

        lines.push(Line::from(Span::styled(
            "Description",
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            entry.description.clone(),
            Style::default().fg(t.text),
        )));
        lines.push(Line::raw(""));

        lines.push(Line::from(Span::styled(
            "Location",
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            entry.path.display().to_string(),
            Style::default().fg(t.accent_dim),
        )));
        lines.push(Line::raw(""));
    } else {
        lines.push(Line::from(Span::styled(
            "Cache Cleaner",
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            "Scans all program caches (~/.cache, Flatpak, AUR, Pacman, Trash).",
            Style::default().fg(t.text_muted),
        )));
        lines.push(Line::raw(""));
    }

    lines.push(Line::from(Span::styled(
        "Cleanup Summary",
        Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
    )));
    push_kv(
        &mut lines,
        "Total Found",
        &format!(
            "{} ({} caches)",
            format_bytes(total_bytes),
            app.cache_entries.len()
        ),
        t.text_muted,
        t.text,
    );
    push_kv(
        &mut lines,
        "Selected",
        &format!("{} ({selected_count} items)", format_bytes(selected_bytes)),
        t.text_muted,
        t.accent,
    );

    if let Some(report) = &app.last_clean_report {
        lines.push(Line::raw(""));
        lines.push(Line::from(Span::styled(
            "Last Cleaned",
            Style::default().fg(t.success).add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            format!(
                "✓ Freed {} across {} cache target(s)",
                format_bytes(report.freed_bytes),
                report.cleaned_items
            ),
            Style::default().fg(t.success).add_modifier(Modifier::BOLD),
        )));
        for err in &report.errors {
            lines.push(Line::from(Span::styled(
                format!("! {err}"),
                Style::default().fg(t.system_red),
            )));
        }
    }

    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(
        "Controls: Space toggle · a select all user caches · Enter clean · r rescan",
        Style::default().fg(t.text_muted),
    )));

    frame.render_widget(
        Paragraph::new(lines)
            .style(Style::default().bg(t.bg))
            .wrap(Wrap { trim: false }),
        padded,
    );
}

fn render_details_pane(frame: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;
    let padded = Rect {
        x: area.x.saturating_add(1),
        y: area.y,
        width: area.width.saturating_sub(2),
        height: area.height,
    };

    let Some(item) = app.selected_item() else {
        frame.render_widget(
            Paragraph::new(" Select a package to inspect its description and usage.")
                .style(Style::default().fg(t.text_muted).bg(t.bg)),
            area,
        );
        return;
    };

    let details = app.details_cache.get(&(item.source, item.id.clone()));

    let title_color = if item.is_system {
        t.system_red
    } else {
        t.accent
    };
    let status_badge = if item.is_system {
        Span::styled(
            " ■ System (Protected) ",
            Style::default()
                .fg(t.system_red)
                .add_modifier(Modifier::BOLD),
        )
    } else if item.installed {
        Span::styled(
            " ● Installed · Removable ",
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(" ○ Available ", Style::default().fg(t.text_muted))
    };

    let mut lines: Vec<Line> = Vec::new();

    lines.push(Line::from(vec![
        Span::styled(
            item.title.clone(),
            Style::default()
                .fg(title_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        status_badge,
    ]));

    let subtitle = if item.title != item.id {
        format!(
            "{}  ·  {} ({})  ·  v{}",
            item.id,
            item.source.label(),
            item.repo,
            item.version
        )
    } else {
        format!("{} ({})  ·  v{}", item.source.label(), item.repo, item.version)
    };
    lines.push(Line::from(Span::styled(
        subtitle,
        Style::default().fg(t.text_muted),
    )));
    lines.push(Line::from(Span::styled(
        "─".repeat(padded.width.min(60) as usize),
        Style::default().fg(t.border),
    )));
    lines.push(Line::raw(""));

    lines.push(Line::from(Span::styled(
        "Description",
        Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
    )));
    let desc_text = details
        .map(|d| d.description.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| (!item.summary.is_empty()).then_some(item.summary.as_str()))
        .unwrap_or("Loading package description...");
    lines.push(Line::from(Span::styled(
        desc_text.to_string(),
        Style::default().fg(t.text),
    )));
    lines.push(Line::raw(""));

    lines.push(Line::from(Span::styled(
        "How to Use",
        Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
    )));
    if let Some(d) = details {
        if d.usage_lines.is_empty() {
            lines.push(Line::from(Span::styled(
                "No direct CLI or desktop entry detected.",
                Style::default().fg(t.text_muted),
            )));
        } else {
            for u in &d.usage_lines {
                lines.push(Line::from(Span::styled(
                    u.clone(),
                    Style::default().fg(t.text),
                )));
            }
        }
    } else {
        lines.push(Line::from(Span::styled(
            "Inspecting package binaries and usage...",
            Style::default().fg(t.text_muted),
        )));
    }
    lines.push(Line::raw(""));

    if let Some(reason) = &item.system_reason {
        lines.push(Line::from(Span::styled(
            "System Protection",
            Style::default()
                .fg(t.system_red)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            format!("{reason}. Marked in red to prevent accidental removal."),
            Style::default().fg(t.system_red),
        )));
        lines.push(Line::raw(""));
    }

    if let Some(d) = details {
        lines.push(Line::from(Span::styled(
            "Package Info",
            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
        )));
        push_kv(&mut lines, "Size", &d.size, t.text_muted, t.text);
        push_kv(&mut lines, "Reason", &d.install_reason, t.text_muted, t.text);
        push_kv(&mut lines, "URL", &d.url, t.text_muted, t.accent_dim);
        push_kv(&mut lines, "Depends On", &d.depends_on, t.text_muted, t.text);
        push_kv(&mut lines, "Required By", &d.required_by, t.text_muted, t.text);
        if item.installed && !item.is_system && d.related_deps.len() > 1 {
            let deps_list = d.related_deps.join(", ");
            push_kv(
                &mut lines,
                "Removes With",
                &deps_list,
                t.text_muted,
                t.accent,
            );
        }
    }

    frame.render_widget(
        Paragraph::new(lines)
            .style(Style::default().bg(t.bg))
            .wrap(Wrap { trim: false }),
        padded,
    );
}

fn push_kv<'a>(
    lines: &mut Vec<Line<'a>>,
    label: &'a str,
    value: &str,
    label_color: Color,
    val_color: Color,
) {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed == "None" {
        return;
    }
    lines.push(Line::from(vec![
        Span::styled(format!("{label:<14}"), Style::default().fg(label_color)),
        Span::styled(trimmed.to_string(), Style::default().fg(val_color)),
    ]));
}

fn render_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;

    let hints = if app.search_active {
        " Enter confirm/search · Esc done · Ctrl+U clear"
    } else if app.mode == AppMode::Cleaner {
        " Tab mode · Space toggle · a all · Enter clean · / search · t theme · r rescan · q quit"
    } else {
        " Space multi-select · Enter run · x clear · s/0-9 PM · t theme · / search · Tab mode · q quit"
    };

    let right = if app.mode == AppMode::Cleaner {
        let (total_b, sel_b, sel_n) = app.cache_totals();
        let scan_tag = if app.loading_caches { "scanning… · " } else { "" };
        let clean_tag = app
            .last_clean_report
            .as_ref()
            .map(|r| format!("Cleaned {} │ ", format_bytes(r.freed_bytes)))
            .unwrap_or_default();
        format!(
            " {clean_tag}{scan_tag}Selected: {} ({sel_n}) / {} ",
            format_bytes(sel_b),
            format_bytes(total_b)
        )
    } else {
        let (total, removable, system) = app.counts_summary();
        let loading_tag = if app.loading_installed || app.loading_available {
            "syncing… · "
        } else {
            ""
        };
        let sel_tag = if app.selected_pkg_keys.is_empty() {
            String::new()
        } else {
            format!("{} selected │ ", app.selected_pkg_keys.len())
        };
        if let Some(notice) = &app.status_notice {
            format!(" {notice} │ {sel_tag}{loading_tag}{total} pkgs ({removable} removable · {system} sys) ")
        } else {
            format!(" {sel_tag}{loading_tag}{total} pkgs ({removable} removable · {system} sys) ")
        }
    };

    let right_len = right.chars().count() as u16;
    let max_left = area.width.saturating_sub(right_len);
    let left = truncate_ellipsis(hints, max_left as usize);
    let pad = area
        .width
        .saturating_sub(left.chars().count() as u16 + right_len);

    let line = Line::from(vec![
        Span::styled(left, Style::default().fg(t.text_muted).bg(t.surface)),
        Span::styled(" ".repeat(pad as usize), Style::default().bg(t.surface)),
        Span::styled(right, Style::default().fg(t.text).bg(t.surface)),
    ]);

    frame.render_widget(Paragraph::new(line), area);
}

fn summarize_pkg_names(items: &[PackageItem]) -> String {
    let names: Vec<String> = items
        .iter()
        .take(6)
        .map(|p| format!("{} ({})", p.title, p.source.short_tag()))
        .collect();
    if items.len() > 6 {
        format!("{} (+{} more)", names.join(", "), items.len() - 6)
    } else {
        names.join(", ")
    }
}

fn render_modal(frame: &mut Frame, app: &App, modal: &ModalState) {
    let t = app.theme;

    let (title, border_color, height, body_lines) = match modal {
        ModalState::ConfirmInstall { items, cmd_preview } => (
            " Confirm Install ",
            t.accent,
            11,
            vec![
                Line::from(vec![
                    Span::styled(
                        format!("Install ({}): ", items.len()),
                        Style::default().fg(t.text_muted),
                    ),
                    Span::styled(
                        summarize_pkg_names(items),
                        Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::raw(""),
                Line::from(Span::styled(
                    format!("Command: {cmd_preview}"),
                    Style::default().fg(t.text),
                )),
                Line::raw(""),
                Line::from(Span::styled(
                    "[Enter] Run install   [Esc] Cancel",
                    Style::default().fg(t.accent),
                )),
            ],
        ),
        ModalState::ConfirmUninstall {
            items,
            cmd_preview,
            related_targets,
        } => {
            let deps_preview = if items.len() == 1 && related_targets.len() > 1 {
                format!(
                    "Removes ({} pkgs incl. deps): {}",
                    related_targets.len(),
                    related_targets.join(", ")
                )
            } else {
                "Removes selected package(s) + exclusive dependencies & configs".to_string()
            };
            (
                " Confirm Full Uninstall ",
                t.accent,
                12,
                vec![
                    Line::from(vec![
                        Span::styled(
                            format!("Remove ({}): ", items.len()),
                            Style::default().fg(t.text_muted),
                        ),
                        Span::styled(
                            summarize_pkg_names(items),
                            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
                        ),
                    ]),
                    Line::raw(""),
                    Line::from(Span::styled(deps_preview, Style::default().fg(t.text))),
                    Line::from(Span::styled(
                        format!("Command: {cmd_preview}"),
                        Style::default().fg(t.text_muted),
                    )),
                    Line::raw(""),
                    Line::from(Span::styled(
                        "[Enter] Uninstall with dependencies   [Esc] Cancel",
                        Style::default().fg(t.accent),
                    )),
                ],
            )
        }
        ModalState::ProtectedSystem { item, reason } => (
            " Protected System Package ",
            t.system_red,
            9,
            vec![
                Line::from(vec![
                    Span::styled("Package: ", Style::default().fg(t.text_muted)),
                    Span::styled(
                        item.title.clone(),
                        Style::default()
                            .fg(t.system_red)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::raw(""),
                Line::from(Span::styled(
                    format!("Reason:  {reason}"),
                    Style::default().fg(t.text),
                )),
                Line::from(Span::styled(
                    "Removing system packages can break your OS.",
                    Style::default().fg(t.system_red),
                )),
                Line::raw(""),
                Line::from(Span::styled(
                    "[Esc / Enter] Close",
                    Style::default().fg(t.text_muted),
                )),
            ],
        ),
        ModalState::ConfirmClean {
            entries,
            total_bytes,
        } => {
            let names: Vec<&str> = entries.iter().take(6).map(|e| e.name.as_str()).collect();
            let extra = if entries.len() > 6 {
                format!(" (+{} more)", entries.len() - 6)
            } else {
                String::new()
            };
            (
                " Confirm Cache Cleanup ",
                t.accent,
                11,
                vec![
                    Line::from(vec![
                        Span::styled("Targets: ", Style::default().fg(t.text_muted)),
                        Span::styled(
                            format!("{} cache item(s)", entries.len()),
                            Style::default().fg(t.text).add_modifier(Modifier::BOLD),
                        ),
                    ]),
                    Line::from(vec![
                        Span::styled("Total to free: ", Style::default().fg(t.text_muted)),
                        Span::styled(
                            format_bytes(*total_bytes),
                            Style::default().fg(t.accent).add_modifier(Modifier::BOLD),
                        ),
                    ]),
                    Line::raw(""),
                    Line::from(Span::styled(
                        format!("{}{extra}", names.join(", ")),
                        Style::default().fg(t.text_muted),
                    )),
                    Line::raw(""),
                    Line::from(Span::styled(
                        "[Enter] Clean junk caches   [Esc] Cancel",
                        Style::default().fg(t.accent),
                    )),
                ],
            )
        }
    };

    let area = centered_rect(70, height, frame.area());
    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(Span::styled(
            title,
            Style::default()
                .fg(border_color)
                .add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color))
        .style(Style::default().bg(t.surface).fg(t.text));

    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(
        Paragraph::new(body_lines)
            .style(Style::default().bg(t.surface))
            .wrap(Wrap { trim: false }),
        Rect {
            x: inner.x.saturating_add(1),
            y: inner.y,
            width: inner.width.saturating_sub(2),
            height: inner.height,
        },
    );
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let w = width.min(area.width.saturating_sub(4)).max(24);
    let h = height.min(area.height.saturating_sub(2)).max(6);
    Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}

fn truncate_ellipsis(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    if max_chars == 1 {
        return "…".to_string();
    }
    let mut out: String = s.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::cleaner::{CacheCategory, CleanReport};
    use crate::pkg::{EnvironmentTools, PackageSource};
    use crate::theme::ThemeId;
    use std::path::PathBuf;

    #[test]
    fn renders_cleanly_at_wide_and_narrow_sizes_for_all_themes_and_modes() {
        let tools = EnvironmentTools {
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
        };
        let mut app = App::new(tools);
        app.installed_packages = vec![
            PackageItem {
                id: "systemd".into(),
                title: "systemd".into(),
                repo: "local".into(),
                version: "257.1".into(),
                source: PackageSource::Pacman,
                installed: true,
                is_system: true,
                system_reason: Some("Core OS".into()),
                summary: "System and service manager".into(),
            },
            PackageItem {
                id: "neovim".into(),
                title: "neovim".into(),
                repo: "local".into(),
                version: "0.11.0".into(),
                source: PackageSource::Pacman,
                installed: true,
                is_system: false,
                system_reason: None,
                summary: "Hyperextensible Vim-based text editor".into(),
            },
        ];
        app.selected_pkg_keys
            .insert((PackageSource::Pacman, "neovim".into()));
        app.cache_entries = vec![CacheEntry {
            name: "zen".into(),
            category: CacheCategory::AppCache,
            path: PathBuf::from("/home/armando/.cache/zen"),
            size_bytes: 256 * 1024 * 1024,
            file_count: 1400,
            selected: true,
            requires_sudo: false,
            description: "Browser cache".into(),
            clean_children_only: false,
            sudo_command: None,
        }];
        app.last_clean_report = Some(CleanReport {
            freed_bytes: 128 * 1024 * 1024,
            cleaned_items: 3,
            errors: Vec::new(),
        });

        for mode in [AppMode::Install, AppMode::Uninstall, AppMode::Cleaner] {
            app.mode = mode;
            app.refilter();
            for theme_id in [ThemeId::Chill, ThemeId::Coffee, ThemeId::Matcha] {
                app.theme_id = theme_id;
                app.theme = crate::theme::Theme::from_id(theme_id);
                for (w, h) in [(140, 40), (80, 24)] {
                    let backend = TestBackend::new(w, h);
                    let mut terminal = Terminal::new(backend).unwrap();
                    terminal.draw(|f| render(f, &app)).unwrap();
                }
            }
        }
    }
}
