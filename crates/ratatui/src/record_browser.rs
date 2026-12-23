//! Reusable Layer-2 `agy`-CLI `/btw`-style inline record browser with full four-mode
//! `RailMode` support (`On`, `Off`, `OuterOnly`, `InnerOnly`), stable global column widths,
//! fixed-width page headers, DEC Mode 2026 synchronized repainting, `p` pin-to-scrollback,
//! `/` live filtering, `Tab` detail expand, `f` fullscreen toggle, `Enter` safe read-only
//! command selection, and spotless ephemeral dismiss.
//!
//! Purely read-only presentation and 100% `#![forbid(unsafe_code)]`.
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    Frame, Terminal, TerminalOptions, Viewport,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table, TableState, Wrap},
};
use std::io::{self, IsTerminal, Write};
use std::time::Duration;
use terminal_ui_contract::{
    chrome::RailMode,
    locale::Locale,
    text::{display_width, truncate_to_width},
    theme::InlineRole,
};

#[derive(Clone, Debug, Default)]
pub struct RecordDetail {
    pub summary: String,
    pub fields: Vec<(String, String)>,
    pub command: Option<String>,
}

#[derive(Clone, Debug)]
pub struct RecordDoc {
    pub title: String,
    pub subtitle: Option<String>,
    pub page_size: usize,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub cell_roles: Vec<Vec<InlineRole>>,
    pub details: Vec<RecordDetail>,
    pub settled_summary: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct BrowserConfig {
    pub locale: Locale,
    pub color: bool,
    pub rail_mode: RailMode,
}

impl Default for BrowserConfig {
    fn default() -> Self {
        Self {
            locale: Locale::EnUs,
            color: true,
            rail_mode: RailMode::On,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BrowserOutcome {
    Dismiss {
        page: usize,
        selected: usize,
    },
    Select {
        summary: String,
        command: String,
        page: usize,
        selected: usize,
    },
    Pin {
        page: usize,
        start: usize,
        end: usize,
    },
}

pub struct BrowserState {
    pub filtered: Vec<usize>,
    pub selected: usize,
    pub page_size: usize,
    pub expanded_detail: bool,
    pub fullscreen: bool,
    pub filtering: bool,
    pub query: String,
}

impl BrowserState {
    pub fn new(total: usize, page_size: usize) -> Self {
        Self {
            filtered: (0..total).collect(),
            selected: 0,
            page_size: page_size.clamp(5, 30),
            expanded_detail: false,
            fullscreen: false,
            filtering: false,
            query: String::new(),
        }
    }

    pub fn total_pages(&self) -> usize {
        if self.filtered.is_empty() {
            1
        } else {
            self.filtered.len().div_ceil(self.page_size)
        }
    }

    pub fn current_page(&self) -> usize {
        if self.filtered.is_empty() {
            0
        } else {
            self.selected / self.page_size
        }
    }

    pub fn page_range(&self) -> (usize, usize) {
        if self.filtered.is_empty() {
            return (0, 0);
        }
        let start = self.current_page() * self.page_size;
        let end = (start + self.page_size).min(self.filtered.len());
        (start, end)
    }

    pub fn move_up(&mut self) {
        if !self.filtered.is_empty() && self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        if !self.filtered.is_empty() && self.selected + 1 < self.filtered.len() {
            self.selected += 1;
        }
    }

    pub fn prev_page(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let p = self.current_page();
        if p > 0 {
            self.selected = (p - 1) * self.page_size;
        } else {
            self.selected = 0;
        }
    }

    pub fn next_page(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let p = self.current_page();
        let last = self.total_pages().saturating_sub(1);
        if p < last {
            self.selected = ((p + 1) * self.page_size).min(self.filtered.len() - 1);
        } else {
            self.selected = self.filtered.len() - 1;
        }
    }

    pub fn go_home(&mut self) {
        self.selected = 0;
    }

    pub fn go_end(&mut self) {
        if !self.filtered.is_empty() {
            self.selected = self.filtered.len() - 1;
        }
    }

    pub fn apply_filter(&mut self, doc: &RecordDoc) {
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            self.filtered = (0..doc.rows.len()).collect();
        } else {
            self.filtered = doc
                .rows
                .iter()
                .enumerate()
                .filter(|(idx, row)| {
                    if row.iter().any(|c| c.to_lowercase().contains(&q)) {
                        return true;
                    }
                    if let Some(det) = doc.details.get(*idx) {
                        if det.summary.to_lowercase().contains(&q) {
                            return true;
                        }
                        if det.fields.iter().any(|(k, v)| {
                            k.to_lowercase().contains(&q) || v.to_lowercase().contains(&q)
                        }) {
                            return true;
                        }
                    }
                    false
                })
                .map(|(idx, _)| idx)
                .collect();
        }
        if self.filtered.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.filtered.len() {
            self.selected = self.filtered.len() - 1;
        }
    }

    pub fn selected_doc_index(&self) -> Option<usize> {
        self.filtered.get(self.selected).copied()
    }
}

fn tr(locale: Locale, en: &'static str, zh: &'static str) -> &'static str {
    match locale {
        Locale::EnUs => en,
        Locale::ZhCn => zh,
    }
}

fn clean_text(value: &str, max_w: usize) -> String {
    let safe: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    truncate_to_width(&safe, max_w.max(1))
}

fn truncate_cells(text: &str, max_w: usize) -> String {
    let clean = clean_text(text, usize::MAX);
    if display_width(&clean) <= max_w || max_w <= 2 {
        return clean;
    }
    let mut out = String::new();
    let mut w = 0usize;
    let limit = max_w.saturating_sub(1);
    for ch in clean.chars() {
        let mut buf = [0u8; 4];
        let cw = display_width(ch.encode_utf8(&mut buf));
        if w + cw > limit {
            break;
        }
        out.push(ch);
        w += cw;
    }
    out.push('…');
    out
}

fn surface_bg(color: bool) -> Color {
    if color {
        Color::Indexed(235)
    } else {
        Color::Reset
    }
}

fn selected_bg(color: bool) -> Color {
    if color {
        Color::Indexed(237)
    } else {
        Color::Reset
    }
}

fn role_style_on(role: InlineRole, color: bool, bg: Color) -> Style {
    if !color {
        return Style::default();
    }
    let base = Style::default().bg(bg);
    match role {
        InlineRole::Plain => base,
        InlineRole::Bold => base.add_modifier(Modifier::BOLD),
        InlineRole::Muted => base.fg(Color::DarkGray),
        InlineRole::Info => base.fg(Color::Cyan),
        InlineRole::Success => base.fg(Color::Green),
        InlineRole::Warning => base.fg(Color::Yellow),
        InlineRole::Danger => base.fg(Color::Red),
        InlineRole::Recovery => base.fg(Color::Magenta),
    }
}

/// Compute globally stable column widths across all rows so turning pages never
/// causes columns or selection highlight bars to jump horizontally.
pub fn compute_column_widths(
    headers: &[String],
    rows: &[Vec<String>],
    inner_w: usize,
) -> Vec<usize> {
    let col_count = headers.len().max(1);
    let mut natural: Vec<usize> = headers
        .iter()
        .map(|h| display_width(&clean_text(h, 48)).max(4))
        .collect();
    if natural.is_empty() {
        return vec![inner_w.max(12)];
    }
    for row in rows {
        for (c_idx, val) in row.iter().enumerate() {
            if c_idx < natural.len() {
                natural[c_idx] = natural[c_idx].max(display_width(&clean_text(val, 160)));
            }
        }
    }
    let gap = col_count.saturating_sub(1) * 2;
    let avail = inner_w.saturating_sub(gap);
    if avail <= col_count * 4 {
        return vec![(avail / col_count).max(4); col_count];
    }

    let sum_nat: usize = natural.iter().sum();
    if sum_nat <= avail {
        let mut expanded = natural.clone();
        let target_idx = natural
            .iter()
            .enumerate()
            .max_by_key(|&(_, w)| *w)
            .map(|(i, _)| i)
            .unwrap_or(col_count - 1);
        expanded[target_idx] += avail - sum_nat;
        return expanded;
    }

    let mut widths = vec![0usize; col_count];
    let mut wide_cols = Vec::new();
    let mut reserved = 0usize;
    for (i, &nw) in natural.iter().enumerate() {
        if nw <= 22 {
            widths[i] = nw;
            reserved += nw;
        } else {
            wide_cols.push(i);
        }
    }

    if !wide_cols.is_empty() && reserved + wide_cols.len() * 12 <= avail {
        let rem = avail - reserved;
        let wide_sum: usize = wide_cols.iter().map(|&i| natural[i]).sum();
        let mut used = 0usize;
        for (pos, &i) in wide_cols.iter().enumerate() {
            let share = if pos + 1 == wide_cols.len() {
                rem.saturating_sub(used)
            } else {
                ((natural[i] * rem) / wide_sum.max(1)).max(12)
            };
            widths[i] = share.min(natural[i]);
            used += widths[i];
        }
        let total_used: usize = widths.iter().sum();
        if total_used < avail
            && let Some(&widest) = wide_cols.iter().max_by_key(|&&i| natural[i])
        {
            widths[widest] += avail - total_used;
        }
        return widths;
    }

    let mut scaled: Vec<usize> = natural
        .iter()
        .map(|&nw| ((nw * avail) / sum_nat.max(1)).max(6))
        .collect();
    let scaled_sum: usize = scaled.iter().sum();
    if scaled_sum > avail {
        let mut excess = scaled_sum - avail;
        while excess > 0 {
            if let Some((idx, _)) = scaled.iter().enumerate().max_by_key(|&(_, w)| *w) {
                if scaled[idx] <= 6 {
                    break;
                }
                scaled[idx] -= 1;
                excess -= 1;
            } else {
                break;
            }
        }
    } else if scaled_sum < avail
        && let Some((idx, _)) = natural.iter().enumerate().max_by_key(|&(_, w)| *w)
    {
        scaled[idx] += avail - scaled_sum;
    }
    scaled
}

struct RawModeGuard;
impl Drop for RawModeGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let mut out = io::stderr();
        let _ = execute!(out, cursor::Show);
    }
}

fn fill_surface(frame: &mut Frame<'_>, surface: Rect, color: bool, show_inner_accent: bool) {
    let bg = surface_bg(color);
    let fill_style = if color {
        Style::default().bg(bg)
    } else {
        Style::default()
    };
    let accent_style = if color {
        Style::default().fg(Color::Cyan).bg(bg)
    } else {
        Style::default()
    };
    let buf = frame.buffer_mut();
    for y in surface.y..surface.bottom() {
        for x in surface.x..surface.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                if show_inner_accent && x == surface.x {
                    cell.set_symbol("▎").set_style(accent_style);
                } else {
                    cell.set_symbol(" ").set_style(fill_style);
                }
            }
        }
    }
}

fn draw_outer_rail(frame: &mut Frame<'_>, area: Rect, color: bool) {
    let rail_style = if color {
        Style::default().fg(Color::DarkGray)
    } else {
        Style::default()
    };
    let buf = frame.buffer_mut();
    for y in area.y..area.bottom() {
        if let Some(cell) = buf.cell_mut((area.x, y)) {
            cell.set_symbol("│").set_style(rail_style);
        }
    }
}

/// Render one frame of the Layer-2 `/btw` browser respecting all four `RailMode` states.
pub fn render_browser_frame(
    frame: &mut Frame<'_>,
    doc: &RecordDoc,
    st: &BrowserState,
    cfg: BrowserConfig,
) {
    let full_area = frame.area();
    if full_area.width < 20 || full_area.height < 8 {
        return;
    }
    let show_outer = cfg.rail_mode.show_outer();
    let show_inner = cfg.rail_mode.show_inner();

    let surface_rect = if st.fullscreen {
        full_area
    } else {
        if show_outer {
            draw_outer_rail(frame, full_area, cfg.color);
        }
        let rail_gutter: u16 = if show_outer {
            if full_area.width >= 52 { 3 } else { 2 }
        } else {
            0
        };
        let right_margin: u16 = if full_area.width >= 64 { 1 } else { 0 };
        let top_breathing: u16 = if full_area.height >= 12 { 1 } else { 0 };
        Rect::new(
            full_area.x.saturating_add(rail_gutter),
            full_area.y.saturating_add(top_breathing),
            full_area.width.saturating_sub(rail_gutter + right_margin),
            full_area.height.saturating_sub(top_breathing),
        )
    };

    fill_surface(frame, surface_rect, cfg.color, show_inner);

    let left_pad: u16 = if show_inner { 2 } else { 1 };
    let right_pad: u16 = 1;
    let inner = Rect::new(
        surface_rect.x.saturating_add(left_pad),
        surface_rect.y,
        surface_rect.width.saturating_sub(left_pad + right_pad),
        surface_rect.height,
    );
    if inner.width < 12 || inner.height < 6 {
        return;
    }

    let bg = surface_bg(cfg.color);
    let has_any_cmd = doc.details.iter().any(|d| d.command.is_some());
    let detail_h: u16 = if st.expanded_detail {
        (inner.height / 2).clamp(4, 8)
    } else if has_any_cmd {
        2
    } else {
        1
    };
    let use_spacer = inner.height >= 16;

    let mut constraints = vec![Constraint::Length(1)];
    if use_spacer {
        constraints.push(Constraint::Length(1));
    }
    constraints.push(Constraint::Min(3));
    constraints.push(Constraint::Length(1));
    constraints.push(Constraint::Length(
        detail_h.min(inner.height.saturating_sub(5)),
    ));
    constraints.push(Constraint::Length(1));

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(inner);

    let (hdr_rect, tbl_rect, div_rect, det_rect, ftr_rect) = if use_spacer {
        (chunks[0], chunks[2], chunks[3], chunks[4], chunks[5])
    } else {
        (chunks[0], chunks[1], chunks[2], chunks[3], chunks[4])
    };

    let (start, end) = st.page_range();
    render_header_bar(
        frame, hdr_rect, doc, st, start, end, cfg.locale, cfg.color, bg,
    );
    render_table(
        frame, tbl_rect, doc, st, start, end, cfg.locale, cfg.color, bg,
    );
    render_divider(frame, div_rect, cfg.color, bg);
    render_detail(frame, det_rect, doc, st, cfg.locale, cfg.color, bg);
    render_footer_bar(frame, ftr_rect, st, has_any_cmd, cfg.locale, cfg.color, bg);
}

#[allow(clippy::too_many_arguments)]
fn render_header_bar(
    frame: &mut Frame<'_>,
    area: Rect,
    doc: &RecordDoc,
    st: &BrowserState,
    start: usize,
    end: usize,
    locale: Locale,
    color: bool,
    bg: Color,
) {
    let page_num = st.current_page() + 1;
    let total_pages = st.total_pages();
    let total_shown = st.filtered.len();
    let page_w = total_pages.to_string().len();
    let num_w = total_shown.max(1).to_string().len();
    let range_str = if total_shown == 0 {
        tr(locale, "0 matches", "0 条匹配").to_owned()
    } else {
        format!("{:>num_w$}-{:>num_w$} / {total_shown}", start + 1, end)
    };
    let right_txt = if st.query.is_empty() {
        if locale == Locale::ZhCn {
            format!("第 {page_num:>page_w$}/{total_pages} 页 · {range_str}")
        } else {
            format!("Page {page_num:>page_w$}/{total_pages} · {range_str}")
        }
    } else if locale == Locale::ZhCn {
        format!(
            "筛选 \"{}\" · 第 {page_num:>page_w$}/{total_pages} 页 ({range_str})",
            clean_text(&st.query, 20)
        )
    } else {
        format!(
            "Filter \"{}\" · Page {page_num:>page_w$}/{total_pages} ({range_str})",
            clean_text(&st.query, 20)
        )
    };

    let total_w = usize::from(area.width);
    let right_w = display_width(&right_txt);
    let left_budget = total_w.saturating_sub(right_w + 3);
    let title_part = format!("◆ {}", clean_text(&doc.title, 48));
    let trunc_title = truncate_cells(&title_part, left_budget);
    let mut left_w = display_width(&trunc_title);
    let mut left_spans = vec![Span::styled(
        trunc_title,
        if color {
            Style::default()
                .fg(Color::Cyan)
                .bg(bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::BOLD)
        },
    )];
    if let Some(sub) = doc.subtitle.as_deref() {
        let sub_seg = format!(" · {}", clean_text(sub, 44));
        let sub_w = display_width(&sub_seg);
        if left_w + sub_w <= left_budget {
            left_spans.push(Span::styled(
                sub_seg,
                role_style_on(InlineRole::Muted, color, bg),
            ));
            left_w += sub_w;
        }
    }
    let pad = total_w.saturating_sub(left_w + right_w);
    if pad > 0 {
        left_spans.push(Span::styled(" ".repeat(pad), Style::default().bg(bg)));
    }
    let right_style = if !st.query.is_empty() && color {
        Style::default().fg(Color::Yellow).bg(bg)
    } else {
        role_style_on(InlineRole::Muted, color, bg)
    };
    left_spans.push(Span::styled(right_txt, right_style));

    frame.render_widget(
        Paragraph::new(Line::from(left_spans)).style(Style::default().bg(bg)),
        area,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_table(
    frame: &mut Frame<'_>,
    area: Rect,
    doc: &RecordDoc,
    st: &BrowserState,
    start: usize,
    end: usize,
    locale: Locale,
    color: bool,
    bg: Color,
) {
    let inner_w = usize::from(area.width).saturating_sub(2);
    let visible_slice = if start <= end && end <= st.filtered.len() {
        &st.filtered[start..end]
    } else {
        &[]
    };
    let widths = compute_column_widths(&doc.headers, &doc.rows, inner_w);

    let hdr_style = if color {
        Style::default()
            .fg(Color::DarkGray)
            .bg(bg)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().add_modifier(Modifier::BOLD)
    };
    let header_cells: Vec<Cell<'_>> = doc
        .headers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            Cell::from(truncate_cells(h, widths.get(i).copied().unwrap_or(12))).style(hdr_style)
        })
        .collect();
    let header = Row::new(header_cells)
        .height(1)
        .style(Style::default().bg(bg));

    let sel_bg = selected_bg(color);
    let mut table_rows = Vec::with_capacity(st.page_size);
    for (page_offset, &doc_idx) in visible_slice.iter().enumerate() {
        let row = doc.rows.get(doc_idx);
        let roles = doc.cell_roles.get(doc_idx);
        let is_sel = start + page_offset == st.selected;
        let row_bg = if is_sel { sel_bg } else { bg };
        let cells: Vec<Cell<'_>> = (0..widths.len())
            .map(|c_idx| {
                let raw = row
                    .and_then(|r| r.get(c_idx))
                    .map(String::as_str)
                    .unwrap_or("-");
                let role = roles
                    .and_then(|rs| rs.get(c_idx))
                    .copied()
                    .unwrap_or(InlineRole::Plain);
                let w = widths[c_idx];
                let txt = truncate_cells(raw, w);
                let mut cell_st = role_style_on(role, color, row_bg);
                if is_sel {
                    cell_st = cell_st.add_modifier(Modifier::BOLD);
                }
                Cell::from(txt).style(cell_st)
            })
            .collect();
        table_rows.push(Row::new(cells).height(1).style(Style::default().bg(row_bg)));
    }

    if table_rows.is_empty() {
        let empty = Paragraph::new(Line::from(Span::styled(
            tr(locale, "No matching records.", "无匹配记录。"),
            role_style_on(InlineRole::Muted, color, bg),
        )))
        .style(Style::default().bg(bg));
        frame.render_widget(empty, area);
        return;
    }

    while table_rows.len() < st.page_size {
        let blank_cells: Vec<Cell<'_>> = (0..widths.len())
            .map(|_| Cell::from("").style(Style::default().bg(bg)))
            .collect();
        table_rows.push(
            Row::new(blank_cells)
                .height(1)
                .style(Style::default().bg(bg)),
        );
    }

    let constraints: Vec<Constraint> = widths
        .iter()
        .map(|&w| Constraint::Length(w as u16))
        .collect();
    let highlight_style = if color {
        Style::default().bg(sel_bg).add_modifier(Modifier::BOLD)
    } else {
        Style::default().add_modifier(Modifier::REVERSED)
    };
    let table = Table::new(table_rows, constraints)
        .header(header)
        .style(Style::default().bg(bg))
        .column_spacing(2)
        .highlight_symbol("▸ ")
        .row_highlight_style(highlight_style);
    let mut tstate = TableState::default().with_selected(Some(st.selected.saturating_sub(start)));
    frame.render_stateful_widget(table, area, &mut tstate);
}

fn render_divider(frame: &mut Frame<'_>, area: Rect, color: bool, bg: Color) {
    let line = "─".repeat(usize::from(area.width));
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            line,
            role_style_on(InlineRole::Muted, color, bg),
        )))
        .style(Style::default().bg(bg)),
        area,
    );
}

fn render_detail(
    frame: &mut Frame<'_>,
    area: Rect,
    doc: &RecordDoc,
    st: &BrowserState,
    locale: Locale,
    color: bool,
    bg: Color,
) {
    let Some(doc_idx) = st.selected_doc_index() else {
        return;
    };
    let max_w = usize::from(area.width);
    let base = Style::default().bg(bg);
    let mut lines: Vec<Line<'_>> = Vec::new();
    if let Some(det) = doc.details.get(doc_idx) {
        if st.expanded_detail && !det.fields.is_empty() {
            for (k, v) in &det.fields {
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("{}  ", clean_text(k, 24)),
                        role_style_on(InlineRole::Muted, color, bg),
                    ),
                    Span::styled(clean_text(v, 240), base),
                ]));
            }
            if let Some(cmd) = det.command.as_deref() {
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("{}  ", tr(locale, "Command", "参考命令")),
                        role_style_on(InlineRole::Info, color, bg),
                    ),
                    Span::styled(
                        clean_text(cmd, 240),
                        role_style_on(InlineRole::Muted, color, bg),
                    ),
                ]));
            }
        } else {
            let lbl = format!("{}  ", tr(locale, "Detail", "详情"));
            let val_budget = max_w.saturating_sub(display_width(&lbl)).max(8);
            let sum = if !det.summary.is_empty() {
                truncate_cells(&det.summary, val_budget)
            } else {
                doc.rows
                    .get(doc_idx)
                    .map(|r| truncate_cells(&r.join(" · "), val_budget))
                    .unwrap_or_default()
            };
            lines.push(Line::from(vec![
                Span::styled(lbl, role_style_on(InlineRole::Info, color, bg)),
                Span::styled(sum, base),
            ]));
            if let Some(cmd) = det.command.as_deref() {
                let clbl = format!("{}  ", tr(locale, "Enter", "回车"));
                let cmd_budget = max_w.saturating_sub(display_width(&clbl)).max(8);
                lines.push(Line::from(vec![
                    Span::styled(clbl, role_style_on(InlineRole::Muted, color, bg)),
                    Span::styled(
                        truncate_cells(cmd, cmd_budget),
                        role_style_on(InlineRole::Muted, color, bg),
                    ),
                ]));
            }
        }
    } else if let Some(row) = doc.rows.get(doc_idx) {
        let lbl = format!("{}  ", tr(locale, "Detail", "详情"));
        let val_budget = max_w.saturating_sub(display_width(&lbl)).max(8);
        lines.push(Line::from(vec![
            Span::styled(lbl, role_style_on(InlineRole::Info, color, bg)),
            Span::styled(truncate_cells(&row.join(" · "), val_budget), base),
        ]));
    }
    let para = if st.expanded_detail {
        Paragraph::new(lines).style(base).wrap(Wrap { trim: false })
    } else {
        Paragraph::new(lines).style(base)
    };
    frame.render_widget(para, area);
}

fn render_footer_bar(
    frame: &mut Frame<'_>,
    area: Rect,
    st: &BrowserState,
    has_any_cmd: bool,
    locale: Locale,
    color: bool,
    bg: Color,
) {
    let hint = if st.filtering {
        if locale == Locale::ZhCn {
            format!(
                "筛选: {}_  · Enter 确认 · Esc 清除",
                clean_text(&st.query, 32)
            )
        } else {
            format!(
                "Filter: {}_  · Enter apply · Esc clear",
                clean_text(&st.query, 32)
            )
        }
    } else if locale == Locale::ZhCn {
        let mode_lbl = if st.fullscreen {
            "f 返回内联"
        } else {
            "f 全屏"
        };
        if has_any_cmd {
            format!(
                "↑↓ 滚动 · ←→ 翻页 · Tab 详情 · / 筛选 · p 固化 · {mode_lbl} · Enter 命令 · q/Esc 关"
            )
        } else {
            format!("↑↓ 滚动 · ←→ 翻页 · Tab 详情 · / 筛选 · p 固化 · {mode_lbl} · q/Esc 无痕收起")
        }
    } else {
        let mode_lbl = if st.fullscreen {
            "f Inline"
        } else {
            "f Fullscreen"
        };
        if has_any_cmd {
            format!(
                "↑↓ Scroll · ←→ Page · Tab Detail · / Filter · p Pin · {mode_lbl} · Enter Cmd · q/Esc Close"
            )
        } else {
            format!(
                "↑↓ Scroll · ←→ Page · Tab Detail · / Filter · p Pin · {mode_lbl} · q/Esc Dismiss"
            )
        }
    };
    let style = if st.filtering && color {
        Style::default().fg(Color::Yellow).bg(bg)
    } else {
        role_style_on(InlineRole::Muted, color, bg)
    };
    let line = truncate_cells(&hint, usize::from(area.width));
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(line, style))).style(Style::default().bg(bg)),
        area,
    );
}

enum KeyOutcome {
    Continue,
    ToggleFullscreen,
    Select,
    Pin,
    Close,
}

fn handle_key(key: event::KeyEvent, doc: &RecordDoc, st: &mut BrowserState) -> KeyOutcome {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return KeyOutcome::Close;
    }
    if st.filtering {
        match key.code {
            KeyCode::Enter => st.filtering = false,
            KeyCode::Esc => {
                st.filtering = false;
                st.query.clear();
                st.apply_filter(doc);
            }
            KeyCode::Backspace => {
                st.query.pop();
                st.apply_filter(doc);
            }
            KeyCode::Char(c) if !c.is_control() && st.query.len() < 48 => {
                st.query.push(c);
                st.apply_filter(doc);
            }
            _ => {}
        }
        return KeyOutcome::Continue;
    }
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => st.move_up(),
        KeyCode::Down | KeyCode::Char('j') => st.move_down(),
        KeyCode::Left | KeyCode::PageUp | KeyCode::Char('h') => st.prev_page(),
        KeyCode::Right | KeyCode::PageDown | KeyCode::Char('l') => st.next_page(),
        KeyCode::Home | KeyCode::Char('g') => st.go_home(),
        KeyCode::End | KeyCode::Char('G') => st.go_end(),
        KeyCode::Tab => st.expanded_detail = !st.expanded_detail,
        KeyCode::Char('/') => st.filtering = true,
        KeyCode::Char('p') | KeyCode::Char('P') => return KeyOutcome::Pin,
        KeyCode::Char('f') | KeyCode::Char('F') => return KeyOutcome::ToggleFullscreen,
        KeyCode::Enter => {
            let has_cmd = st
                .selected_doc_index()
                .and_then(|i| doc.details.get(i))
                .and_then(|d| d.command.as_ref())
                .is_some();
            if has_cmd {
                return KeyOutcome::Select;
            }
            st.expanded_detail = !st.expanded_detail;
        }
        KeyCode::Esc | KeyCode::Char('q') => return KeyOutcome::Close,
        _ => {}
    }
    KeyOutcome::Continue
}

/// Draw one DEC Mode 2026 synchronized frame, optionally clearing Ratatui's previous-frame
/// diff buffer inside the sync window so page turns produce zero CJK half-glyph artifacts.
pub fn draw_sync<F>(
    term: &mut Terminal<CrosstermBackend<io::Stderr>>,
    full_repaint: bool,
    draw_fn: F,
) -> io::Result<()>
where
    F: FnOnce(&mut Frame<'_>),
{
    let _ = term.backend_mut().write_all(b"\x1b[?2026h");
    let res = (|| -> io::Result<()> {
        if full_repaint {
            term.clear()?;
        }
        term.draw(draw_fn)?;
        Ok(())
    })();
    let _ = term.backend_mut().write_all(b"\x1b[?2026l");
    let _ = term.backend_mut().flush();
    res
}

/// Run the interactive Layer-2 `/btw` inline record browser on `stderr` (preserving `stdout`).
pub fn run_record_browser(doc: &RecordDoc, cfg: BrowserConfig) -> io::Result<BrowserOutcome> {
    if !io::stderr().is_terminal() {
        return Err(io::Error::other("not_a_terminal"));
    }
    if doc.rows.is_empty() {
        return Ok(BrowserOutcome::Dismiss {
            page: 0,
            selected: 0,
        });
    }
    let mut st = BrowserState::new(doc.rows.len(), doc.page_size);

    let (_, term_rows) = terminal::size().unwrap_or((100, 30));
    if term_rows < 10 {
        return Err(io::Error::other("terminal_too_short"));
    }
    let has_any_cmd = doc.details.iter().any(|d| d.command.is_some());
    let base_rows = doc.rows.len().min(st.page_size) as u16;
    let detail_lines: u16 = if has_any_cmd { 2 } else { 1 };
    let desired_h = base_rows + detail_lines + 7;
    let inline_h = desired_h.min(term_rows.saturating_sub(2)).max(10);

    loop {
        terminal::enable_raw_mode()?;
        let _raw_guard = RawModeGuard;

        if st.fullscreen {
            let mut err = io::stderr();
            execute!(err, EnterAlternateScreen, cursor::Hide)?;
            let backend = CrosstermBackend::new(io::stderr());
            let mut term = Terminal::new(backend)?;
            let mut outcome: Option<BrowserOutcome> = None;
            let mut switch_mode = false;
            let mut needs_draw = true;
            let mut needs_full_repaint = true;
            loop {
                if needs_draw {
                    draw_sync(&mut term, needs_full_repaint, |f| {
                        render_browser_frame(f, doc, &st, cfg);
                    })?;
                    needs_draw = false;
                    needs_full_repaint = false;
                }
                if !event::poll(Duration::from_millis(250))? {
                    continue;
                }
                match event::read()? {
                    Event::Resize(_, _) => {
                        needs_draw = true;
                        needs_full_repaint = true;
                    }
                    Event::Key(key) if key.kind == KeyEventKind::Press => {
                        let prev = (
                            st.current_page(),
                            st.filtered.len(),
                            st.expanded_detail,
                            st.filtering,
                            st.query.len(),
                        );
                        match handle_key(key, doc, &mut st) {
                            KeyOutcome::Continue => {
                                needs_draw = true;
                                needs_full_repaint = prev
                                    != (
                                        st.current_page(),
                                        st.filtered.len(),
                                        st.expanded_detail,
                                        st.filtering,
                                        st.query.len(),
                                    );
                            }
                            KeyOutcome::ToggleFullscreen => {
                                st.fullscreen = false;
                                switch_mode = true;
                                break;
                            }
                            KeyOutcome::Pin => {
                                let (start, end) = st.page_range();
                                outcome = Some(BrowserOutcome::Pin {
                                    page: st.current_page(),
                                    start,
                                    end,
                                });
                                break;
                            }
                            KeyOutcome::Select => {
                                if let Some(i) = st.selected_doc_index()
                                    && let Some(det) = doc.details.get(i)
                                    && let Some(cmd) = det.command.clone()
                                {
                                    outcome = Some(BrowserOutcome::Select {
                                        summary: det.summary.clone(),
                                        command: cmd,
                                        page: st.current_page(),
                                        selected: i,
                                    });
                                    break;
                                }
                            }
                            KeyOutcome::Close => {
                                outcome = Some(BrowserOutcome::Dismiss {
                                    page: st.current_page(),
                                    selected: st.selected_doc_index().unwrap_or(0),
                                });
                                break;
                            }
                        }
                    }
                    _ => {}
                }
            }
            let _ = execute!(term.backend_mut(), LeaveAlternateScreen, cursor::Show);
            drop(_raw_guard);
            if !switch_mode {
                return Ok(outcome.unwrap_or(BrowserOutcome::Dismiss {
                    page: st.current_page(),
                    selected: st.selected_doc_index().unwrap_or(0),
                }));
            }
        } else {
            let mut err = io::stderr();
            execute!(err, cursor::Hide)?;
            let backend = CrosstermBackend::new(io::stderr());
            let mut term = Terminal::with_options(
                backend,
                TerminalOptions {
                    viewport: Viewport::Inline(inline_h),
                },
            )?;
            let mut outcome: Option<BrowserOutcome> = None;
            let mut switch_mode = false;
            let mut last_y: u16 = 0;
            let mut needs_draw = true;
            let mut needs_full_repaint = true;
            loop {
                if needs_draw {
                    draw_sync(&mut term, needs_full_repaint, |f| {
                        last_y = f.area().y;
                        render_browser_frame(f, doc, &st, cfg);
                    })?;
                    needs_draw = false;
                    needs_full_repaint = false;
                }
                if !event::poll(Duration::from_millis(250))? {
                    continue;
                }
                match event::read()? {
                    Event::Resize(_, _) => {
                        needs_draw = true;
                        needs_full_repaint = true;
                    }
                    Event::Key(key) if key.kind == KeyEventKind::Press => {
                        let prev = (
                            st.current_page(),
                            st.filtered.len(),
                            st.expanded_detail,
                            st.filtering,
                            st.query.len(),
                        );
                        match handle_key(key, doc, &mut st) {
                            KeyOutcome::Continue => {
                                needs_draw = true;
                                needs_full_repaint = prev
                                    != (
                                        st.current_page(),
                                        st.filtered.len(),
                                        st.expanded_detail,
                                        st.filtering,
                                        st.query.len(),
                                    );
                            }
                            KeyOutcome::ToggleFullscreen => {
                                st.fullscreen = true;
                                switch_mode = true;
                                break;
                            }
                            KeyOutcome::Pin => {
                                let (start, end) = st.page_range();
                                outcome = Some(BrowserOutcome::Pin {
                                    page: st.current_page(),
                                    start,
                                    end,
                                });
                                break;
                            }
                            KeyOutcome::Select => {
                                if let Some(i) = st.selected_doc_index()
                                    && let Some(det) = doc.details.get(i)
                                    && let Some(cmd) = det.command.clone()
                                {
                                    outcome = Some(BrowserOutcome::Select {
                                        summary: det.summary.clone(),
                                        command: cmd,
                                        page: st.current_page(),
                                        selected: i,
                                    });
                                    break;
                                }
                            }
                            KeyOutcome::Close => {
                                outcome = Some(BrowserOutcome::Dismiss {
                                    page: st.current_page(),
                                    selected: st.selected_doc_index().unwrap_or(0),
                                });
                                break;
                            }
                        }
                    }
                    _ => {}
                }
            }
            let _ = term.backend_mut().write_all(b"\x1b[?2026h");
            let _ = term.clear();
            let _ = execute!(
                term.backend_mut(),
                cursor::MoveTo(0, last_y),
                Clear(ClearType::FromCursorDown),
                cursor::Show
            );
            let _ = term.backend_mut().write_all(b"\x1b[?2026l");
            let _ = term.backend_mut().flush();
            drop(_raw_guard);
            if !switch_mode {
                return Ok(outcome.unwrap_or(BrowserOutcome::Dismiss {
                    page: st.current_page(),
                    selected: st.selected_doc_index().unwrap_or(0),
                }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    fn sample_doc() -> RecordDoc {
        let mut rows = Vec::new();
        let mut details = Vec::new();
        for i in 1..=15 {
            let comp = if i <= 10 { "pek-codex-agent" } else { "hub" };
            let st = if i <= 10 {
                "↺ 已回退补偿"
            } else {
                "✓ 已应用"
            };
            rows.push(vec![
                format!("2026-12-{i:02}T00:00:00Z"),
                comp.into(),
                st.into(),
            ]);
            details.push(RecordDetail {
                summary: format!("{comp} · {}", "x".repeat(160)),
                fields: vec![],
                command: Some(format!(
                    "sudo jit service upgrade demo --rollback op-{i} --dry-run"
                )),
            });
        }
        RecordDoc {
            title: "升级历史 · demo".into(),
            subtitle: Some("共 15 条记录".into()),
            page_size: 10,
            headers: vec!["记录时间".into(), "组件".into(), "状态".into()],
            rows,
            cell_roles: vec![],
            details,
            settled_summary: Some("已收起".into()),
        }
    }

    #[test]
    fn all_four_rail_modes_render_expected_layer_geometry() {
        let doc = sample_doc();
        let st = BrowserState::new(doc.rows.len(), 10);

        for (mode, expect_outer, expect_inner_col) in [
            (RailMode::On, true, Some(3u16)),
            (RailMode::OuterOnly, true, None),
            (RailMode::InnerOnly, false, Some(0u16)),
            (RailMode::Off, false, None),
        ] {
            let backend = TestBackend::new(100, 19);
            let mut term = Terminal::new(backend).unwrap();
            let cfg = BrowserConfig {
                locale: Locale::ZhCn,
                color: true,
                rail_mode: mode,
            };
            term.draw(|f| render_browser_frame(f, &doc, &st, cfg))
                .unwrap();
            let buf = term.backend().buffer();
            if expect_outer {
                assert_eq!(
                    buf[(0, 1)].symbol(),
                    "│",
                    "mode {mode:?} missing outer rail"
                );
            } else {
                assert_ne!(
                    buf[(0, 1)].symbol(),
                    "│",
                    "mode {mode:?} should hide outer rail"
                );
            }
            if let Some(col) = expect_inner_col {
                assert_eq!(
                    buf[(col, 1)].symbol(),
                    "▎",
                    "mode {mode:?} missing inner accent at col {col}"
                );
                assert_eq!(buf[(col, 1)].bg, Color::Indexed(235));
            } else {
                for x in 0..6u16 {
                    assert_ne!(
                        buf[(x, 1)].symbol(),
                        "▎",
                        "mode {mode:?} should hide inner accent"
                    );
                }
            }
        }
    }

    #[test]
    fn paging_locks_columns_header_digits_and_pads_last_page() {
        let doc = sample_doc();
        let mut st = BrowserState::new(doc.rows.len(), 10);
        let backend = TestBackend::new(100, 19);
        let mut term = Terminal::new(backend).unwrap();
        let cfg = BrowserConfig {
            locale: Locale::ZhCn,
            color: true,
            rail_mode: RailMode::On,
        };
        term.draw(|f| render_browser_frame(f, &doc, &st, cfg))
            .unwrap();
        let find_x = |b: &ratatui::buffer::Buffer, y: u16, sym: &str| -> Option<u16> {
            (0..100u16).find(|&x| b[(x, y)].symbol() == sym)
        };
        let p1_page_x = find_x(term.backend().buffer(), 1, "页");
        let p1_comp_x = find_x(term.backend().buffer(), 3, "组");

        st.next_page();
        term.clear().unwrap();
        term.draw(|f| render_browser_frame(f, &doc, &st, cfg))
            .unwrap();
        let buf2 = term.backend().buffer();
        assert_eq!(find_x(buf2, 1, "页"), p1_page_x);
        assert_eq!(find_x(buf2, 3, "组"), p1_comp_x);
        for y in 9..14 {
            assert_eq!(buf2[(10, y)].symbol(), " ");
            assert_eq!(buf2[(10, y)].bg, Color::Indexed(235));
        }
    }
}
