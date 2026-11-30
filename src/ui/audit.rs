//! Audit log: every change, newest first, as a virtualised list of compact
//! one-line rows ("timestamp · user", section, description). Filters: user,
//! date range (the last six months by default), section, staff, action type,
//! and a search over the descriptions.

use chrono::{Months, NaiveDate};
use egui::{Align, Button, Frame, Label, Layout, Margin, RichText, ScrollArea, Stroke, Vec2};
use egui_phosphor::regular as icon;

use crate::dates::fmt_date;
use crate::model::{AuditEntry, Data, Id};
use crate::query::{distinct_audit_users, filter_audit, AuditFilter};
use crate::session::Session;
use crate::ui::app::{Ctx, Toast};
use crate::ui::theme::{medium, Palette};
use crate::ui::widgets::{
    chip_select, date_picker_opt, empty_state, search_box, section_chip, section_color,
    SEARCH_W,
};

/// Height of one list row (a single line of text).
const ROW_H: f32 = 24.0;
/// Width of the "timestamp · user" column.
const WHEN_W: f32 = 190.0;
/// How far back the list reaches unless the dates are changed.
const DEFAULT_MONTHS: u32 = 6;

/// (chip label, action prefix) for the action-type filter.
const ACTIONS: [(&str, &str); 13] = [
    ("Record", "record."),
    ("Delay", "delay."),
    ("Skip", "stage."),
    ("Due date", "due."),
    ("Staff", "staff."),
    ("Assignment", "assignment."),
    ("Section", "section."),
    ("Test", "test."),
    ("Schedule rule", "rule."),
    ("Settings", "settings."),
    ("Import", "import."),
    ("Lock", "lock."),
    ("Revert", "history."),
];

#[derive(Default)]
pub(crate) struct AuditState {
    pub filter: AuditFilter,
    /// The default date range has been put in place (on first showing).
    ranged: bool,
    /// Asking whether to revert: (revision when asked).
    confirm: Option<u64>,
    /// Matching entries for (revision, filter).
    cache: Option<(u64, FilterKey, Vec<AuditEntry>)>,
}

type FilterKey = (
    Option<String>,
    Option<NaiveDate>,
    Option<NaiveDate>,
    Option<Id>,
    Option<Id>,
    Option<String>,
    String,
);

fn key(f: &AuditFilter) -> FilterKey {
    (
        f.user.clone(),
        f.from,
        f.to,
        f.section.clone(),
        f.staff.clone(),
        f.action_prefix.clone(),
        f.text.trim().to_owned(),
    )
}

/// The start of the default range: six months before `today`.
fn default_from(today: NaiveDate) -> NaiveDate {
    today
        .checked_sub_months(Months::new(DEFAULT_MONTHS))
        .unwrap_or(today)
}

/// Filters as they start out: everything from the last six months.
fn default_filter(today: NaiveDate) -> AuditFilter {
    AuditFilter {
        from: Some(default_from(today)),
        ..AuditFilter::default()
    }
}

impl AuditState {
    /// Re-filters only when the data revision or the filter changed.
    fn refresh(&mut self, session: &Session) {
        let (rev, k) = (session.revision(), key(&self.filter));
        if matches!(&self.cache, Some((r, fk, _)) if *r == rev && *fk == k) {
            return;
        }
        let entries = filter_audit(session.data(), &self.filter)
            .into_iter()
            .cloned()
            .collect();
        self.cache = Some((rev, k, entries));
    }
}

pub(crate) fn show(ui: &mut egui::Ui, cx: &mut Ctx, state: &mut AuditState) {
    let pal = cx.pal;
    if !state.ranged {
        state.filter = default_filter(cx.today);
        state.ranged = true;
    }
    if revert_bar(ui, cx, &mut state.confirm) {
        let msg = match cx.session.revert_latest(cx.now) {
            Ok(what) => format!("Reverted: {what}"),
            Err(e) => format!("Couldn't revert: {e}"),
        };
        cx.toasts.push(Toast::new(msg));
    }
    ui.add_space(8.0);
    let data = cx.session.data();
    filters(ui, pal, data, &mut state.filter, cx.today);
    ui.add_space(6.0);
    state.refresh(cx.session);
    let entries = &state.cache.as_ref().expect("refreshed above").2;
    range_line(ui, pal, &mut state.filter, cx.today, entries.len(), data.audit.len());
    ui.add_space(6.0);
    if entries.is_empty() {
        let (title, body) = if data.audit.is_empty() {
            (
                "Nothing here yet",
                "Changes appear here as soon as anyone edits the data.",
            )
        } else {
            (
                "No matches",
                "No changes match these filters. Try widening the dates.",
            )
        };
        empty_state(ui, title, body);
        return;
    }
    Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            let height = (ui.available_height() - 16.0).max(240.0);
            ScrollArea::vertical()
                .id_salt("audit_rows")
                .max_height(height)
                .auto_shrink([false, true])
                .show_rows(ui, ROW_H, entries.len(), |ui, range| {
                    for e in &entries[range] {
                        row(ui, pal, data, e);
                    }
                });
        });
}

/// Which dates the list covers, said plainly, with a one-click way to the
/// other common choice (the last six months, or every date).
fn range_line(
    ui: &mut egui::Ui,
    pal: &Palette,
    f: &mut AuditFilter,
    today: NaiveDate,
    shown: usize,
    total: usize,
) {
    let six = default_from(today);
    let is_default = f.from == Some(six) && f.to.is_none();
    let what = match (f.from, f.to) {
        _ if is_default => format!(
            "Showing the last 6 months: {} to today",
            fmt_date(six)
        ),
        (None, None) => "Showing all dates".to_owned(),
        (Some(a), None) => format!("Showing {} to today", fmt_date(a)),
        (None, Some(b)) => format!("Showing everything up to {}", fmt_date(b)),
        (Some(a), Some(b)) => format!("Showing {} to {}", fmt_date(a), fmt_date(b)),
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            RichText::new(format!("{}  {what}", icon::CALENDAR_BLANK))
                .family(medium())
                .color(pal.text),
        );
        ui.label(
            RichText::new(format!("\u{b7}  {shown} of {total} changes"))
                .color(pal.muted),
        );
        if is_default {
            if ui.link("Show all dates").clicked() {
                f.from = None;
                f.to = None;
            }
        } else if ui.link("Back to the last 6 months").clicked() {
            f.from = Some(six);
            f.to = None;
        }
    });
}

/// How many of a change's lines the question lists.
const REVERT_LINES: usize = 8;

/// The latest change that can be reverted and the button that does, which
/// asks first. Returns true when it is to be reverted now.
fn revert_bar(ui: &mut egui::Ui, cx: &Ctx, confirm: &mut Option<u64>) -> bool {
    let pal = cx.pal;
    let editing = cx.session.is_editing();
    let rev = cx.session.revision();
    // Something changed since it was asked (or editing ended): ask again.
    if *confirm != Some(rev) || !editing {
        *confirm = None;
    }
    let latest = cx.session.data().undo.last();
    let mut go = false;
    Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let Some(u) = latest else {
                ui.label(
                    RichText::new(
                        "Nothing to revert yet. Changes made from now on can be reverted, latest first.",
                    )
                    .color(pal.muted),
                );
                return;
            };
            let more = match u.details.len() - 1 {
                0 => String::new(),
                n => format!(" (and {n} more)"),
            };
            ui.horizontal(|ui| {
                let button = Button::new(format!(
                    "{}  Revert latest change",
                    icon::ARROW_COUNTER_CLOCKWISE
                ));
                if ui
                    .add_enabled(editing && confirm.is_none(), button)
                    .on_disabled_hover_text("Start editing to make changes")
                    .clicked()
                {
                    *confirm = Some(rev);
                }
                ui.label(
                    RichText::new(format!(
                        "{} \u{b7} {}",
                        u.at.format("%-d %b %Y %H:%M"),
                        u.by
                    ))
                    .size(12.0)
                    .color(pal.muted),
                );
                ui.add(
                    Label::new(
                        RichText::new(format!("{}{more}", u.details[0])).color(pal.text),
                    )
                    .truncate(),
                );
            });
            if confirm.is_some() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Revert this change? Everything goes back to how it was before it.")
                        .family(medium())
                        .color(pal.text),
                );
                for d in u.details.iter().take(REVERT_LINES) {
                    ui.label(RichText::new(format!("\u{2022} {d}")).color(pal.muted));
                }
                if u.details.len() > REVERT_LINES {
                    ui.label(
                        RichText::new(format!("and {} more", u.details.len() - REVERT_LINES))
                            .color(pal.muted),
                    );
                }
                ui.horizontal(|ui| {
                    if ui
                        .button(RichText::new("Revert").color(pal.red_fg))
                        .clicked()
                    {
                        go = true;
                        *confirm = None;
                    }
                    if ui.button("Cancel").clicked() {
                        *confirm = None;
                    }
                });
            }
        });
    go
}

fn row(ui: &mut egui::Ui, pal: &Palette, data: &Data, e: &AuditEntry) {
    let width = ui.available_width();
    // The section it concerns, when it names one that still exists.
    let section = e
        .refs
        .get("section_id")
        .and_then(|id| Some((data.section(id)?, section_color(data, id)?)));
    ui.allocate_ui_with_layout(
        Vec2::new(width, ROW_H),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_size(Vec2::new(width, ROW_H));
            ui.spacing_mut().item_spacing.x = 8.0;
            let when = e.at.format("%-d %b %Y %H:%M");
            ui.allocate_ui_with_layout(
                Vec2::new(WHEN_W, ROW_H),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_min_width(WHEN_W);
                    ui.add(
                        Label::new(
                            RichText::new(format!("{when} \u{b7} {}", e.by))
                                .size(12.0)
                                .color(pal.muted),
                        )
                        .truncate(),
                    );
                },
            );
            if let Some((sec, color)) = section {
                section_chip(ui, pal, &sec.name, color);
            }
            if e.reverted {
                ui.label(RichText::new("Reverted").size(12.0).color(pal.yellow_fg));
            }
            let mut text = RichText::new(&e.detail).color(pal.text);
            if e.reverted {
                text = text.color(pal.muted).strikethrough();
            }
            ui.add(Label::new(text).truncate());
        },
    );
}

fn filters(ui: &mut egui::Ui, pal: &Palette, data: &Data, f: &mut AuditFilter, today: NaiveDate) {
    let users: Vec<(String, String)> = distinct_audit_users(data)
        .into_iter()
        .map(|u| (u.clone(), u))
        .collect();
    let sections: Vec<(Id, String)> = data
        .sections_sorted()
        .into_iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    let mut staff: Vec<(Id, String)> = data
        .staff
        .iter()
        .map(|s| (s.id.clone(), s.name.clone()))
        .collect();
    staff.sort_by_key(|(_, n)| n.to_lowercase());
    let actions: Vec<(String, String)> = ACTIONS
        .iter()
        .map(|(l, p)| ((*p).to_owned(), (*l).to_owned()))
        .collect();
    let default = default_filter(today);
    ui.horizontal_wrapped(|ui| {
        search_box(ui, &mut f.text, "Search descriptions", SEARCH_W);
        chip_select(ui, "User", &mut f.user, &users);
        chip_select(ui, "Section", &mut f.section, &sections);
        chip_select(ui, "Staff", &mut f.staff, &staff);
        chip_select(ui, "Action", &mut f.action_prefix, &actions);
        date_bound(ui, pal, "From", &mut f.from, today, "audit_from");
        date_bound(ui, pal, "To", &mut f.to, today, "audit_to");
        if key(f) != key(&default)
            && ui
                .add(Button::new(RichText::new("Clear filters").color(pal.muted)).frame(false))
                .on_hover_text("Back to every change from the last 6 months")
                .clicked()
        {
            *f = default;
        }
    });
}

/// An optional date bound: a date field that opens the picker when clicked
/// (it fills in no date until one is picked), plus a clear button once set.
pub(crate) fn date_bound(
    ui: &mut egui::Ui,
    pal: &Palette,
    label: &str,
    value: &mut Option<NaiveDate>,
    today: NaiveDate,
    salt: &str,
) {
    if value.is_some() {
        ui.label(RichText::new(label).color(pal.muted));
    }
    date_picker_opt(ui, value, &format!("{label} date"), today, salt);
    if value.is_some()
        && ui
            .add(Button::new(icon::X).frame(false))
            .on_hover_text(format!("Clear {} date", label.to_lowercase()))
            .clicked()
    {
        *value = None;
    }
}
