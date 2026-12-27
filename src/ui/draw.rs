//! Rendering. Uses only the 16 terminal colors.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, HighlightSpacing, List, ListItem, ListState, Padding, Paragraph, Scrollbar,
    ScrollbarOrientation, ScrollbarState, Wrap,
};

use nucleo_matcher::Utf32Str;

use super::state::{Browser, VIEWS, View, pattern};

impl Browser {
    pub(super) fn draw(&mut self, f: &mut Frame) {
        let [top, search, body, bottom] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(3),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .areas(f.area());
        let [left, right] = if body.width >= 90 {
            Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)]).areas(body)
        } else {
            Layout::vertical([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(body)
        };
        self.draw_tabs(f, top);
        self.draw_search(f, search);
        self.draw_list(f, left);
        self.draw_info(f, right);
        self.draw_help(f, bottom);
    }

    fn draw_tabs(&self, f: &mut Frame, area: Rect) {
        let mut spans = vec![" vx ".bold().black().on_blue(), "  ".into()];
        for (view, label) in VIEWS {
            let count = match view {
                View::Installed => self.all.iter().filter(|p| p.installed).count(),
                View::All => self.all.len(),
                View::Updates => self.updates.len(),
            };
            let text = format!(" {label} {count} ");
            spans.push(if view == self.view {
                text.bold().reversed()
            } else {
                text.dim()
            });
            spans.push(" ".into());
        }
        if self.loading {
            spans.push("  loading…".yellow());
        }
        f.render_widget(Paragraph::new(Line::from(spans)), area);
    }

    fn draw_search(&self, f: &mut Frame, area: Rect) {
        let mut spans = vec!["❯ ".bold().blue(), Span::raw(self.query.as_str())];
        if self.typing {
            spans.push("▏".blue());
        }
        if self.query.is_empty() {
            spans.push("search packages".dim());
        }
        let block = panel(String::new(), self.typing);
        let inner = block.inner(area);
        f.render_widget(block, area);
        f.render_widget(Paragraph::new(Line::from(spans)), inner);
        if !self.query.is_empty() {
            let count = format!("{} found", self.shown.len());
            f.render_widget(Paragraph::new(count.dim()).right_aligned(), inner);
        }
    }

    fn draw_list(&mut self, f: &mut Frame, area: Rect) {
        let title = match self.view {
            View::Installed if self.query.is_empty() => " installed ",
            View::Updates => " updates ",
            _ => " all packages ",
        };
        let mut block = panel(title.into(), false);
        if !self.marked.is_empty() {
            block = block.title_bottom(format!(" {} marked ", self.marked.len()).magenta());
        }
        // borders and padding take 4 columns, the selection bar 2 more
        let width = area.width.saturating_sub(6) as usize;
        let height = (area.height.saturating_sub(2) as usize).max(1);
        let selected = self.list.selected().unwrap_or(0);
        self.offset = self
            .offset
            .min(selected)
            .max((selected + 1).saturating_sub(height))
            .min(self.shown.len().saturating_sub(height));

        let pattern = pattern(&self.query);
        let mut buf = Vec::new();
        let mut items = Vec::new();
        for (row, &i) in self.shown.iter().enumerate().skip(self.offset).take(height) {
            let p = &self.all[i];
            let mark = if self.marked.contains(&p.name) {
                "◆ ".magenta()
            } else if self.updates.contains_key(&p.name) {
                "↑ ".yellow()
            } else if p.installed && title != " installed " {
                "● ".green()
            } else {
                "  ".into()
            };
            let version = clip(&p.version, width / 3);
            let room = width.saturating_sub(2 + version.chars().count() + 1);
            let name = clip(&p.name, room);
            let gap = room - name.chars().count() + 1;

            let mut found = Vec::new();
            pattern.indices(Utf32Str::new(&name, &mut buf), &mut self.matcher, &mut found);
            let mut spans = vec![mark];
            spans.extend(name.chars().enumerate().map(|(n, c)| {
                if found.contains(&(n as u32)) {
                    c.to_string().yellow().bold()
                } else {
                    Span::raw(c.to_string())
                }
            }));
            spans.push(Span::raw(" ".repeat(gap)));
            // grey text would vanish on the grey selection bar
            spans.push(if row == selected {
                version.white()
            } else {
                version.dim()
            });
            items.push(ListItem::new(Line::from(spans)));
        }
        let list = List::new(items)
            .block(block)
            .highlight_symbol(Line::from("▌ ".blue()))
            .highlight_spacing(HighlightSpacing::Always)
            .highlight_style(
                Style::new()
                    .bg(Color::DarkGray)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            );
        let mut window = ListState::default();
        window.select((!self.shown.is_empty()).then(|| selected - self.offset));
        f.render_stateful_widget(list, area, &mut window);
        if self.shown.is_empty() {
            let text = match (self.loading, self.view) {
                (true, _) => "loading…",
                (false, View::Updates) if self.query.is_empty() => "system is up to date",
                _ => "nothing found",
            };
            let middle = Rect {
                y: area.y + area.height / 2,
                height: 1,
                ..area.inner(Margin::new(2, 0))
            };
            f.render_widget(Paragraph::new(text.dim()).centered(), middle);
        }

        if self.shown.len() > height {
            let mut bar = ScrollbarState::new(self.shown.len() - height).position(self.offset);
            f.render_stateful_widget(
                Scrollbar::new(ScrollbarOrientation::VerticalRight)
                    .begin_symbol(None)
                    .end_symbol(None)
                    .track_symbol(Some("│"))
                    .thumb_symbol("┃"),
                area.inner(Margin::new(0, 1)),
                &mut bar,
            );
        }
    }

    fn draw_info(&mut self, f: &mut Frame, area: Rect) {
        let width = area.width.saturating_sub(4) as usize;
        let mut lines: Vec<Line> = Vec::new();
        if let Some(p) = self.current() {
            let state = if p.installed {
                "  installed".green()
            } else {
                "  not installed".dim()
            };
            lines.push(Line::from(vec![p.name.clone().bold().blue(), state]));
            lines.push(Line::from(p.desc.clone().italic()));
            lines.push(Line::default());
            if let Some(new) = self.updates.get(&p.name) {
                lines.push(field("update", format!("{} → {new}", p.version)).yellow());
            }
            lines.push(field("version", p.version.clone()));
            match self.info.get(&p.name) {
                None => lines.push(Line::from("…".dim())),
                Some(props) => {
                    let get = |key: &str| props.iter().find(|(k, _)| k == key).map(|(_, v)| v);
                    for (key, label) in [
                        ("installed_size", "size"),
                        ("license", "license"),
                        ("homepage", "home"),
                        ("repository", "repo"),
                    ] {
                        if let Some(value) = get(key).and_then(|v| v.first()) {
                            lines.push(field(label, value.clone()));
                        }
                    }
                    for (key, title) in [("run_depends", "depends on"), ("required_by", "needed by")] {
                        if let Some(list) = get(key) {
                            lines.push(Line::default());
                            lines.push(heading(title, list.len(), width));
                            lines.extend(columns(list, width));
                        }
                    }
                }
            }
        }
        let text = Paragraph::new(lines).wrap(Wrap { trim: false });
        // do not scroll past the end
        let rows = text.line_count(area.width.saturating_sub(4)) as u16;
        self.scroll = self.scroll.min(rows.saturating_sub(area.height.saturating_sub(2)));
        let text = text
            .block(panel(" info ".into(), false))
            .scroll((self.scroll, 0));
        f.render_widget(text, area);
    }

    fn draw_help(&self, f: &mut Frame, area: Rect) {
        let keys: &[(&str, &str)] = if self.typing {
            &[("↑↓", "move"), ("enter", "install"), ("tab", "view"), ("esc", "more keys")]
        } else {
            &[
                ("/", "search"),
                ("space", "mark"),
                ("enter", "install"),
                ("x", "remove"),
                ("U", "upgrade"),
                ("d/u", "scroll"),
                ("q", "quit"),
            ]
        };
        let mut spans = vec![" ".into()];
        for (key, label) in keys {
            spans.push(key.bold().blue());
            spans.push(format!(" {label}   ").dim());
        }
        f.render_widget(Paragraph::new(Line::from(spans)), area);
    }
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// "title 3 ─────"
fn heading(title: &str, count: usize, width: usize) -> Line<'static> {
    let used = title.len() + count.to_string().len() + 2;
    Line::from(vec![
        title.to_string().cyan().bold(),
        format!(" {count} ").dim(),
        "─".repeat(width.saturating_sub(used)).dim(),
    ])
}

/// Dependency names without version bounds, laid out in as many columns as fit.
fn columns(deps: &[String], width: usize) -> Vec<Line<'static>> {
    let names: Vec<&str> = deps
        .iter()
        .map(|d| d.split(['<', '>', '=']).next().unwrap_or(d))
        .collect();
    let cell = names.iter().map(|n| n.chars().count()).max().unwrap_or(0) + 3;
    let per_row = (width / cell).clamp(1, 3);
    names
        .chunks(per_row)
        .map(|row| Line::from(row.iter().map(|n| format!("{n:<cell$}")).collect::<String>()))
        .collect()
}

fn panel(title: String, active: bool) -> Block<'static> {
    let color = if active { Color::Blue } else { Color::DarkGray };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(color))
        .padding(Padding::horizontal(1))
        .title(title.bold().fg(Color::Reset))
}

fn field(label: &str, value: String) -> Line<'static> {
    Line::from(vec![format!("{label:>8}  ").cyan(), value.into()])
}
