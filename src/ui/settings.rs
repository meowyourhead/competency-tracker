//! Settings: seven title bar tabs for sections and test systems,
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
use egui::{Button, Margin, RichText, Stroke};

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
    if state.tab == SettingsTab::Admins {
        ui.set_width(admins::preferred_width(ui, cx.pal));
    }
    let tip=match state.tab {
        SettingsTab::Appearance=>"Select a style and a light or dark mode. This preference is saved locally.",
        SettingsTab::Sections=>"Edit section names, add tests and select the schedule for each test.",
        SettingsTab::Schedule=>"Edit the default rule or create a separate schedule. Save changes before refreshing dates.",
        SettingsTab::Admins=>"Compare access by role. Unlock admin mode to change standard user permissions.",
        SettingsTab::Report=>"Choose what to include. Open Preview report to check page layout before exporting.",
        SettingsTab::Import=>"Import a workbook, review imported entries or export your records.",
        SettingsTab::General=>"Review display and shared tracker preferences. Only authorised editors can change shared settings.",
    };
    super::guide::mark(
        ui,
        egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), 150.)),
        state.tab.label(),
        tip,
    );
    if state.tab == SettingsTab::Appearance {
        appearance(ui, cx.pal, theme);
        return;
    }
    if !cx.session.is_editing() {
        ui.add_space(4.0);
        ui.label(
            RichText::new("You're viewing. Start editing to change settings.").color(cx.pal.muted),
        );
    }
    if !cx.session.is_admin() && state.tab != SettingsTab::Admins {
        ui.weak("Standard user permissions apply. Unlock full access in Admins.");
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

fn tab_widths(ui: &egui::Ui) -> [f32; 7] {
    SettingsTab::ALL.map(|tab| {
        ui.painter()
            .layout_no_wrap(
                tab.label().into(),
                egui::FontId::new(12., super::theme::medium()),
                ui.visuals().text_color(),
            )
            .size()
            .x
            .ceil()
            + 10.
    })
}

pub(super) fn tabs_width(ui: &egui::Ui) -> f32 {
    tab_widths(ui).iter().sum::<f32>() + 12. + 56.
}

pub(super) fn title_tabs(ui: &mut egui::Ui, pal: &Palette, tab: &mut SettingsTab) {
    use egui::{vec2, Align2, Sense, WidgetInfo, WidgetType};
    let mut widths = tab_widths(ui);
    let room = ui.available_width();
    let spare = (room - widths.iter().sum::<f32>() - 13.).max(0.);
    let extra = (spare / 7.).floor().min(12.);
    for w in &mut widths {
        *w += extra;
    }
    let overflow = widths.iter().sum::<f32>() + 12. > room;
    let current = SettingsTab::ALL.iter().position(|t| t == tab).unwrap_or(0);
    let mut remaining = room - if overflow { 44. } else { 0. };
    let mut shown = [false; 7];
    // Keep the active tab visible, then fill remaining space in navigation order.
    for i in std::iter::once(current).chain(0..7) {
        if !shown[i] && widths[i] <= remaining {
            remaining -= widths[i] + 2.;
            shown[i] = true;
        }
    }
    ui.spacing_mut().item_spacing.x = 2.;
    let start = ui.cursor().left();
    for (i, t) in SettingsTab::ALL.into_iter().enumerate() {
        if !shown[i] {
            continue;
        }
        let selected = t == *tab;
        let (rect, resp) = ui.allocate_exact_size(vec2(widths[i], 30.), Sense::click());
        let p = ui.painter();
        if selected {
            p.rect_filled(rect, 9, pal.text);
        } else if resp.hovered() || resp.has_focus() {
            p.rect_filled(rect, 9, pal.text.gamma_multiply(0.055));
        }
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            t.label(),
            egui::FontId::new(12., super::theme::medium()),
            if selected {
                pal.bg
            } else if resp.hovered() || resp.has_focus() {
                pal.text
            } else {
                pal.muted
            },
        );
        if resp.has_focus() {
            p.rect_stroke(
                rect.expand(1.),
                10,
                Stroke::new(1.5, pal.accent),
                egui::StrokeKind::Outside,
            );
        }
        resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, selected, t.label()));
        if resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            *tab = t;
        }
    }
    if overflow {
        let menu = super::widgets::icon_button(
            ui,
            pal,
            egui_phosphor::regular::DOTS_THREE,
            "More settings",
        );
        egui::Popup::menu(&menu).show(|ui| {
            ui.set_min_width(150.);
            for (i, t) in SettingsTab::ALL.into_iter().enumerate() {
                if !shown[i] && ui.button(t.label()).clicked() {
                    *tab = t;
                    ui.close();
                }
            }
        });
    }
    let rect = egui::Rect::from_x_y_ranges(
        start..=ui.cursor().left() - 2.,
        ui.max_rect().center().y - 15. ..=ui.max_rect().center().y + 15.,
    );
    super::guide::mark(ui,rect,"Settings tabs","Choose a tab to manage the tracker. On smaller windows, open the three dots for more settings.");
}

/// A titled card spanning the page width.
pub(super) fn card<R>(
    ui: &mut egui::Ui,
    pal: &Palette,
    title: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let inner = super::theme::panel_frame(pal, 14)
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(crate::ui::theme::subheading(title).color(pal.text));
            ui.add_space(6.0);
            add(ui)
        });
    if pal.valley {
        super::valley::trim(ui.painter(), inner.response.rect);
    }
    ui.add_space(12.0);
    inner.inner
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
                (Theme::StardewValley, "Stardew Valley"),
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
