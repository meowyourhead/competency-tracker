//! Audit log: every change, newest first, as a virtualised list of compact
//! one-line rows ("timestamp · user", section, description). Filters: user,
//! date range (the last six months by default), section, staff, action type,
//! and a search over the descriptions.
//!
//! A single undo checks dependencies, keeps later changes, and records a correction.
//! Going back to a point: pointing at a change that can still be reverted
//! offers "Revert to before this". Choosing it washes that change and every
//! later one, marks the point with a rule under it, and asks first; the
//! changes are then reverted in turn, latest first.

use crate::model::Permission;
use chrono::{Months, NaiveDate};
use egui::{Align, Button, Frame, Label, Layout, Margin, Rect, RichText, ScrollArea, Stroke, Vec2};
use egui_phosphor::regular as icon;

use crate::dates::fmt_date;
use crate::model::{AuditEntry, Data, Id};
use crate::query::{distinct_audit_users, filter_audit_indexed, AuditFilter};
use crate::session::Session;
use crate::ui::app::{Ctx, Toast};
use crate::ui::theme::{medium, Palette};
use crate::ui::widgets::{
    chip_select, date_picker_opt, empty_state, search_box, section_chip, section_color, SEARCH_W,
};
use crate::undo;

/// Height of one list row (a single line of text).
const ROW_H: f32 = 26.0;

fn event_text(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .family(super::theme::history_font())
        .size(15.)
}

/// Width of the "timestamp · user" column.
const WHEN_W: f32 = 214.0;
/// How far back the list reaches unless the dates are changed.
const DEFAULT_MONTHS: u32 = 6;

/// (chip label, action prefix) for the action-type filter.
const ACTIONS: [(&str, &str); 14] = [
    ("Admin access", "admin."),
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
    /// Asking whether to undo the latest revert: (revision when asked).
    confirm_undo: Option<u64>,
    /// The point chosen to go back to, while asking.
    point: Option<Point>,
    /// Matching entries, with their index in the audit log, for (revision, filter).
    cache: Option<(u64, FilterKey, Vec<(usize, AuditEntry)>)>,
}

/// A point to go back to: just before the change that made `audit[index]`.
#[derive(Clone, Copy, PartialEq)]
struct Point {
    /// Data revision when it was chosen; anything since and it's dropped.
    rev: u64,
    index: usize,
    /// How many changes that reverts, latest first.
    steps: usize,
    only: bool,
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
        let entries = filter_audit_indexed(session.data(), &self.filter)
            .into_iter()
            .map(|(i, e)| (i, e.clone()))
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
    let editing = cx.session.is_editing() && cx.session.allows(Permission::Rollback);
    let rev = cx.session.revision();
    // Something changed since the point was chosen (or editing ended): drop it.
    if state.point.is_some_and(|p| p.rev != rev) || !editing {
        state.point = None;
    }
    if let Some(p) = state.point {
        match if p.only {
            one_bar(ui, cx, p)
        } else {
            point_bar(ui, cx, p)
        } {
            Some(true) => {
                let msg = match if p.only {
                    cx.session.undo_one(p.index, cx.now)
                } else {
                    cx.session.revert_steps(p.steps, cx.now)
                } {
                    Ok(_) if p.only => {
                        "Undid the selected action. Later edits were kept.".to_owned()
                    }
                    Ok(_) if p.steps == 1 => "Reverted 1 change".to_owned(),
                    Ok(_) => format!("Reverted {} changes", p.steps),
                    Err(e) => format!("Couldn't revert: {e}"),
                };
                cx.toasts.push(Toast::new(msg));
                state.point = None;
            }
            Some(false) => state.point = None,
            None => {}
        }
    } else if cx.session.allows(Permission::Rollback) {
        if undo_revert_bar(ui, cx, &mut state.confirm_undo) {
            let msg = match cx.session.undo_revert(cx.now) {
                Ok(_) => "Revert undone".to_owned(),
                Err(e) => format!("Couldn't undo the revert: {e}"),
            };
            cx.toasts.push(Toast::new(msg));
        }
        if state.confirm_undo.is_some() {
            state.confirm = None;
        }
        if revert_bar(ui, cx, &mut state.confirm) {
            let msg = match cx.session.revert_latest(cx.now) {
                Ok(what) => format!("Reverted: {what}"),
                Err(e) => format!("Couldn't revert: {e}"),
            };
            cx.toasts.push(Toast::new(msg));
        }
        if state.confirm.is_some() {
            state.confirm_undo = None;
        }
    }
    ui.add_space(8.0);
    let data = cx.session.data();
    let guide_top = ui.cursor().top();
    filters(ui, pal, data, &mut state.filter, cx.today);
    crate::ui::guide::strip(ui,guide_top,"Find an edit","Set the date range and filters to locate an action. Rollback always considers the full history.");
    ui.add_space(6.0);
    state.refresh(cx.session);
    let entries = &state.cache.as_ref().expect("refreshed above").2;
    // The audit entries the chosen point would revert.
    let washed = state
        .point
        .map(|p| {
            let mut ranges = undo::audit_ranges(data, p.steps);
            if p.only {
                ranges.truncate(1);
            }
            ranges
        })
        .unwrap_or_default();
    let rows = RowCx {
        pal,
        data,
        editing,
        washed: &washed,
        point: state.point.map(|p| p.index),
        only: state.point.is_some_and(|p| p.only),
    };
    let mut chosen = None;
    range_line(
        ui,
        pal,
        &mut state.filter,
        cx.today,
        entries.len(),
        data.audit.len(),
    );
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
    super::guide::mark(ui,Rect::from_min_size(ui.cursor().min,Vec2::new(ui.available_width(),120.)),"Review changes","Hover an action to undo it alone or roll back that action and everything after it. Review the confirmation before saving.");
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
                    for (i, e) in &entries[range] {
                        if let Some((steps, only)) = row(ui, &rows, *i, e) {
                            chosen = Some(Point {
                                rev,
                                index: *i,
                                steps,
                                only,
                            });
                        }
                    }
                });
        });
    if chosen.is_some() {
        state.point = chosen;
        state.confirm = None;
    }
}

fn one_bar(ui: &mut egui::Ui, cx: &Ctx, p: Point) -> Option<bool> {
    let data = cx.session.data();
    let selected = undo::latest(data, p.steps).last()?;
    let mut answer = None;
    let key = ui
        .id()
        .with(("selective_check", p.rev, p.index, cx.session.is_admin()));
    let issue = ui
        .data(|d| d.get_temp::<Option<String>>(key))
        .unwrap_or_else(|| {
            let msg = if selected.affects_access() && !cx.session.is_admin() {
                Some("Only admins can undo changes to access.".into())
            } else {
                undo::check_one(data, p.index).err()
            };
            ui.data_mut(|d| d.insert_temp(key, msg.clone()));
            msg
        });
    Frame::new()
        .fill(cx.pal.card)
        .stroke(Stroke::new(1., cx.pal.accent))
        .corner_radius(8)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.heading("Undo only this action?");
            ui.label("Later changes will stay in place. This correction will appear in History.");
            if selected.details.len() > 1 {
                ui.strong("These edits were saved together and will be undone together.");
            }
            ScrollArea::vertical()
                .id_salt("selected_action")
                .max_height(105.)
                .show(ui, |ui| {
                    for line in &selected.details {
                        ui.label(event_text(line));
                    }
                });
            if let Some(msg) = &issue {
                ui.colored_label(cx.pal.red_fg, msg);
            }
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(issue.is_none(), Button::new("Confirm single undo"))
                    .clicked()
                {
                    answer = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(false);
                }
            });
        });
    answer
}

/// Asks whether to go back to the chosen point, listing what that reverts,
/// latest first. `Some(true)` to revert now, `Some(false)` to cancel.
fn point_bar(ui: &mut egui::Ui, cx: &Ctx, p: Point) -> Option<bool> {
    let pal = cx.pal;
    let data = cx.session.data();
    let changes: Vec<&undo::UndoEntry> = undo::latest(data, p.steps).collect();
    let oldest = changes.last()?;
    let mut answer = None;
    Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.5, pal.red_fg))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(format!(
                    "Go back to just before {}?",
                    oldest.at.format("%-d %b %Y %-I:%M %p")
                ))
                .size(16.0)
                .family(medium())
                .color(pal.text),
            );
            let n = p.steps;
            let what = if n == 1 {
                "This reverts 1 change.".to_owned()
            } else {
                format!("Full rollback. This restores the state before this action, undoing it and every later change ({n} in total), including edits hidden by filters.")
            };
            ui.label(
                RichText::new(format!(
                    "{what} They stay in the list below, marked Reverted."
                ))
                .color(pal.muted),
            );
            ui.add_space(6.0);
            for u in changes.iter().take(REVERT_LINES) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        RichText::new(format!(
                            "{} \u{b7} {}",
                            u.at.format("%-d %b %Y %-I:%M %p"),
                            u.by
                        ))
                        .size(12.0)
                        .color(pal.muted),
                    );
                    ui.add(Label::new(event_text(undo::summary(u)).color(pal.text)).truncate());
                });
            }
            if changes.len() > REVERT_LINES {
                ui.label(
                    RichText::new(format!("and {} earlier", changes.len() - REVERT_LINES))
                        .color(pal.muted),
                );
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let label = if n == 1 {
                    "Revert 1 change".to_owned()
                } else {
                    format!("Revert {n} changes")
                };
                if ui
                    .button(RichText::new(label).color(pal.red_fg).family(medium()))
                    .clicked()
                {
                    answer = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(false);
                }
            });
        });
    answer
}

/// What every row needs to know.
struct RowCx<'a> {
    pal: &'a Palette,
    data: &'a Data,
    editing: bool,
    /// Audit entries the chosen point would revert.
    washed: &'a [std::ops::Range<usize>],
    /// The audit entry the chosen point goes back to just before.
    point: Option<usize>,
    only: bool,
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
        _ if is_default => format!("Showing the last 6 months: {} to today", fmt_date(six)),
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
        ui.label(RichText::new(format!("\u{b7}  {shown} of {total} changes")).color(pal.muted));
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

/// The latest revert and the button that undoes it, which asks first; only
/// while there is a revert to undo. Returns true when it is to be undone now.
fn undo_revert_bar(ui: &mut egui::Ui, cx: &Ctx, confirm: &mut Option<u64>) -> bool {
    let pal = cx.pal;
    let editing = cx.session.is_editing();
    let rev = cx.session.revision();
    if *confirm != Some(rev) || !editing {
        *confirm = None;
    }
    let Some(r) = undo::latest_revert(cx.session.data()) else {
        return false;
    };
    let mut go = false;
    Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let button = Button::new(format!("{}  Undo revert", icon::ARROW_CLOCKWISE));
                if ui
                    .add_enabled(editing && confirm.is_none(), button)
                    .on_hover_text("Bring back the changes this revert took away")
                    .on_disabled_hover_text("Start editing to make changes")
                    .clicked()
                {
                    *confirm = Some(rev);
                }
                ui.label(
                    RichText::new(format!(
                        "{} \u{b7} {}",
                        r.at.format("%-d %b %Y %-I:%M %p"),
                        r.by
                    ))
                    .size(12.0)
                    .color(pal.muted),
                );
                ui.add(Label::new(event_text(undo::summary(r)).color(pal.text)).truncate());
            });
            if confirm.is_none() {
                return;
            }
            let back: Vec<&undo::UndoEntry> = r.reverted().collect();
            ui.add_space(6.0);
            let what = match back.len() {
                1 => "the change it reverted comes back".to_owned(),
                n => format!("the {n} changes it reverted come back"),
            };
            ui.label(
                RichText::new(format!("Undo this revert? Everything goes back to how it was just before it, and {what}:"))
                    .family(medium())
                    .color(pal.text),
            );
            for u in back.iter().take(REVERT_LINES) {
                ui.label(
                    event_text(format!("\u{2022} {}", undo::summary(u))).color(pal.muted),
                );
            }
            if back.len() > REVERT_LINES {
                ui.label(
                    RichText::new(format!("and {} more", back.len() - REVERT_LINES))
                        .color(pal.muted),
                );
            }
            ui.horizontal(|ui| {
                if ui
                    .button(RichText::new("Undo revert").color(pal.accent).family(medium()))
                    .clicked()
                {
                    go = true;
                    *confirm = None;
                }
                if ui.button("Cancel").clicked() {
                    *confirm = None;
                }
            });
        });
    ui.add_space(6.0);
    go
}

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
                        u.at.format("%-d %b %Y %-I:%M %p"),
                        u.by
                    ))
                    .size(12.0)
                    .color(pal.muted),
                );
                ui.add(
                    Label::new(
                        event_text(format!("{}{more}", u.details[0])).color(pal.text),
                    )
                    .truncate(),
                );
            });
            if confirm.is_none() && cx.session.data().undo.len() > 1 {
                ui.label(
                    RichText::new(format!(
                        "To go further back, hover a row. Undo only that action to keep later edits, or roll back everything with \u{201c}Revert to before this\u{201d}. The last {} changes can be reverted.",
                        cx.session.data().undo.len()
                    ))
                    .size(12.0)
                    .color(pal.muted),
                );
            }
            if confirm.is_some() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Revert this change? Everything goes back to how it was before it.")
                        .family(medium())
                        .color(pal.text),
                );
                for d in u.details.iter().take(REVERT_LINES) {
                    ui.label(event_text(format!("\u{2022} {d}")).color(pal.muted));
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

/// One change on one line. Returns how many changes going back to just
/// before it takes, when "Revert to before this" was clicked.
fn row(ui: &mut egui::Ui, rc: &RowCx, index: usize, e: &AuditEntry) -> Option<(usize, bool)> {
    let (pal, data) = (rc.pal, rc.data);
    let width = ui.available_width();
    let rect = Rect::from_min_size(ui.cursor().min, Vec2::new(width, ROW_H));
    let hovered = ui.rect_contains_pointer(rect);
    let steps = undo::steps_back_to(data, index);
    let washed = rc.washed.iter().any(|r| r.contains(&index));
    let is_point = rc.point == Some(index);
    if washed {
        // To be reverted: a red wash with a rail down its left edge.
        let p = ui.painter();
        p.rect_filled(rect, 0.0, pal.red_bg);
        p.rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(3.0, ROW_H)),
            0.0,
            pal.red_fg,
        );
    } else if hovered && steps.is_some() {
        ui.painter()
            .rect_filled(rect.expand2(Vec2::new(6.0, 0.0)), 4.0, pal.grey_bg);
    }
    if is_point && !rc.only {
        // The point gone back to: everything above this rule is reverted.
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            Stroke::new(2.0, pal.red_fg),
        );
    }
    // The section it concerns, when it names one that still exists.
    let section = e
        .refs
        .get("section_id")
        .and_then(|id| Some((data.section(id)?, section_color(data, id)?)));
    let mut clicked = false;
    let mut only = false;
    ui.allocate_ui_with_layout(
        Vec2::new(width, ROW_H),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.set_min_size(Vec2::new(width, ROW_H));
            ui.spacing_mut().item_spacing.x = 8.0;
            if is_point {
                ui.label(
                    RichText::new(if rc.only {
                        "Undo only this action".to_owned()
                    } else {
                        format!("{}  Back to before this", icon::ARROW_BEND_LEFT_UP)
                    })
                    .size(12.0)
                    .family(medium())
                    .color(pal.red_fg),
                );
            } else if steps.is_some() && hovered {
                let b = Button::new(
                    RichText::new(format!(
                        "{}  Revert to before this",
                        icon::ARROW_COUNTER_CLOCKWISE
                    ))
                    .size(12.0),
                )
                .small();
                clicked = ui
                    .add_enabled(rc.editing, b)
                    .on_hover_text("Revert this change and every later one, latest first")
                    .on_disabled_hover_text("Start editing to make changes")
                    .clicked();
                only = ui
                    .add_enabled(rc.editing, Button::new("Undo only this action").small())
                    .on_hover_text("Keep later changes. The app checks for dependencies first.")
                    .clicked();
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let when = e.at.format("%-d %b %Y %-I:%M %p");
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
                let mut text = event_text(&e.detail).color(pal.text);
                if e.reverted || washed {
                    text = text.color(pal.muted).strikethrough();
                }
                ui.add(Label::new(text).truncate());
            });
        },
    );
    if clicked || only {
        steps.map(|n| (n, only))
    } else {
        None
    }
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
