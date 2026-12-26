//! Settings: a segmented control over seven tabs: sections and test systems,
//! schedule rules, general settings, import / export, the audit report admins and appearance.
//! Each tab lives in its own file under `settings/`. Every change needs edit
//! mode; exports and "Open folder" work while viewing.

mod admins;
mod general;
mod import_export;
mod report;
mod review;
mod schedule;
mod sections_tests;
use crate::model::Permission;
use crate::prefs::Theme;
use egui::{Button, Frame, Margin, RichText, Stroke};

use crate::model::Data;
use crate::ops::{Actor, OpError};
use crate::ui::app::{Ctx, Toast};
use crate::ui::import_wizard::{self, ImportWizard};
use crate::ui::theme::Palette;
use crate::ui::widgets::segmented;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SettingsTab {
    #[default]
    Sections,
    Schedule,
    General,
    Import,
    Report,
    Admins,
    Appearance,
}

impl SettingsTab {
    const ALL: [SettingsTab; 7] = [
        SettingsTab::Sections,
        SettingsTab::Schedule,
        SettingsTab::General,
        SettingsTab::Import,
        SettingsTab::Report,
        SettingsTab::Admins,
        SettingsTab::Appearance,
    ];

    fn label(self) -> &'static str {
        match self {
            SettingsTab::Sections => "Sections & tests",
            SettingsTab::Schedule => "Schedule",
            SettingsTab::General => "General",
            SettingsTab::Import => "Import & export",
            SettingsTab::Report => "Audit report",
            SettingsTab::Admins => "Admins",
            SettingsTab::Appearance => "Appearance",
        }
    }
}

#[derive(Default)]
pub(crate) struct SettingsState {
    pub tab: SettingsTab,
    /// The Excel import wizard, while open.
    pub wizard: Option<ImportWizard>,
    sections: sections_tests::SectionsTab,
    schedule: schedule::ScheduleTab,
    general: general::GeneralTab,
    admins: admins::AdminTab,
    import: import_export::ImportTab,
    report: report::ReportTab,
}

pub(crate) fn show(ui: &mut egui::Ui, cx: &mut Ctx, state: &mut SettingsState, theme: &mut Theme) {
    if state.tab != SettingsTab::Admins || !cx.session.is_editing() {
        state.admins = Default::default();
    }
    if !cx.session.allows(Permission::Import) {
        state.wizard = None;
    }
    if let Some(wizard) = &mut state.wizard {
        if ui
            .add(Button::new(RichText::new("\u{2190} Settings").color(cx.pal.muted)).frame(false))
            .clicked()
        {
            state.wizard = None;
            return;
        }
        ui.add_space(4.0);
        if import_wizard::show(ui, cx, wizard) {
            state.wizard = None;
            state.tab = SettingsTab::Import;
        }
        return;
    }
    let guide_top = ui.cursor().top();
    tabs(ui, cx.pal, &mut state.tab);
    crate::ui::guide::strip(ui,guide_top,"Settings tabs","Manage sections and schedules, preview reports, compare permissions in Admins or choose a theme in Appearance.");
    let tip=match state.tab {
        SettingsTab::Appearance=>"Select a style and a light or dark mode. This preference is saved locally.",
        SettingsTab::Sections=>"Edit section names, add tests and select the schedule for each test.",
        SettingsTab::Schedule=>"Edit the default rule or create a separate schedule. Save changes before refreshing dates.",
        SettingsTab::Admins=>"Unlock admin mode to compare and change standard user permissions.",
        SettingsTab::Report=>"Choose what to include. Open Preview report to check page layout before exporting.",
        SettingsTab::Import=>"Import a workbook, review imported entries or export your records.",
        SettingsTab::General=>"Review display and shared tracker preferences. Only authorised editors can change shared settings.",
    };
    super::guide::mark(
        ui,
        egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), 150.)),
        "Current settings",
        tip,
    );
    if state.tab == SettingsTab::Appearance {
        ui.add_space(14.);
        appearance(ui, cx.pal, theme);
        return;
    }
    if !cx.session.is_editing() {
        ui.add_space(4.0);
        ui.label(
            RichText::new("You're viewing. Start editing to change settings.").color(cx.pal.muted),
        );
    }
    ui.add_space(14.0);
    if !cx.session.is_admin() && state.tab != SettingsTab::Admins {
        ui.label("Standard user permissions apply. Unlock full access in Admins.");
    }
    match state.tab {
        SettingsTab::Appearance => unreachable!(),
        SettingsTab::Admins => admins::show(ui, cx, &mut state.admins),
        SettingsTab::Sections => sections_tests::show(ui, cx, &mut state.sections),
        SettingsTab::Schedule => schedule::show(ui, cx, &mut state.schedule),
        SettingsTab::General => general::show(ui, cx, &mut state.general),
        SettingsTab::Report => report::show(ui, cx, &mut state.report),
        SettingsTab::Import => {
            if import_export::show(ui, cx, &mut state.import) {
                state.wizard = Some(ImportWizard::default());
            }
        }
    }
}

fn tabs(ui: &mut egui::Ui, pal: &Palette, tab: &mut SettingsTab) {
    let labels = SettingsTab::ALL.map(SettingsTab::label);
    let current = SettingsTab::ALL.iter().position(|t| t == tab).unwrap_or(0);
    if let Some(i) = segmented(ui, pal, current, &labels) {
        *tab = SettingsTab::ALL[i];
    }
}

/// A titled card spanning the page width.
pub(super) fn card<R>(
    ui: &mut egui::Ui,
    pal: &Palette,
    title: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let inner = Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(crate::ui::theme::subheading(title).color(pal.text));
            ui.add_space(6.0);
            add(ui)
        })
        .inner;
    ui.add_space(12.0);
    inner
}

/// Runs an audited operation; a toast reports failure (prefixed by `fail`),
/// success (`done`, unless empty) or that edit mode is needed.
pub(super) fn apply<R>(
    cx: &mut Ctx,
    permission: Permission,
    done: &str,
    fail: &str,
    f: impl FnOnce(&mut Data, &Actor) -> Result<R, OpError>,
) -> Option<R> {
    if !cx.session.can_edit(permission) {
        return None;
    }
    let msg = match cx.session.mutate(cx.now, f) {
        Some(Ok(r)) => {
            if !done.is_empty() {
                cx.toasts.push(Toast::new(done));
            }
            return Some(r);
        }
        Some(Err(e)) => format!("{fail}: {e}"),
        None => "Start editing to make changes".to_owned(),
    };
    cx.toasts.push(Toast::new(msg));
    None
}

fn appearance(ui: &mut egui::Ui, pal: &Palette, theme: &mut Theme) {
    card(ui, pal, "Appearance", |ui| {
        ui.label("Choose a theme for this computer. Use the sun or moon in the title bar to switch modes.");
        ui.add_space(10.);
        ui.horizontal_wrapped(|ui| {
            for (base, name) in [
                (Theme::Light, "Claude"),
                (Theme::Glass, "Glass"),
                (Theme::Gruvbox, "Gruvbox"),
                (Theme::Catppuccin, "Catppuccin"),
            ] {
                let variant = if theme.dark() { base.toggle() } else { base };
                let p = crate::ui::theme::palette(variant);
                let selected = *theme == variant;
                let response = ui.add(
                    Button::new(RichText::new(name).color(p.text).size(16.))
                        .min_size(egui::vec2(144., 84.))
                        .fill(p.card)
                        .stroke(Stroke::new(
                            if selected { 2.5 } else { 1. },
                            if selected { pal.accent } else { pal.border },
                        )),
                );
                let center = response.rect.center();
                for (i, color) in [p.sidebar, p.border, p.accent, p.text]
                    .into_iter()
                    .enumerate()
                {
                    ui.painter().circle_filled(
                        center + egui::vec2(i as f32 * 16. - 24., 23.),
                        5.,
                        color,
                    );
                }
                if response.clicked() {
                    *theme = variant;
                }
            }
        });
        ui.add_space(10.);
        if let Some(i) = segmented(ui, pal, theme.dark() as usize, &["Light", "Dark"]) {
            if i != theme.dark() as usize {
                *theme = theme.toggle();
            }
        }
    });
}
