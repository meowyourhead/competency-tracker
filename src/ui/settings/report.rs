//! Settings → Audit report: tick what to include, then export to Excel or PDF
//! (see `crate::report`). Works while viewing.

use crate::model::Permission;
use std::path::Path;

use chrono::NaiveDate;
use egui::{Button, Color32, Label, RichText, Sense};
use egui_phosphor::regular as icon;

use super::card;
use super::import_export::save_dialog;
use crate::dates::fmt_date;
use crate::model::Id;
use crate::report::{export_audit_report, preview, FileType, MatrixDates, Options, Part, Preview};
use crate::report::{
    pdf::{Face, Pages, Step, RULE},
    pdf_preview,
};
use crate::ui::app::{Ctx, Toast};
use crate::ui::audit::date_bound;
use crate::ui::theme::{medium, Palette};
use crate::ui::widgets::{chip_select, segmented};

#[derive(Default)]
pub(super) struct ReportTab {
    opts: Options,
    popup: Option<ReportPopup>,
    /// What the report would hold, for (revision, date, options).
    cache: Option<(u64, NaiveDate, Options, Preview)>,
}

pub(super) fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut ReportTab) {
    let pal = cx.pal;
    let data = cx.session.data();
    let opts = &mut st.opts;
    // A section deleted since it was picked.
    if opts
        .section
        .as_ref()
        .is_some_and(|s| data.section(s).is_none())
    {
        opts.section = None;
    }
    let mut export = None;
    card(ui, pal, "Audit report", |ui| {
        ui.label(RichText::new("Tick what to include, then export.").color(pal.muted));
        ui.add_space(8.0);
        egui::Grid::new("report_parts")
            .num_columns(2)
            .spacing([28.0, 4.0])
            .min_row_height(28.0)
            .show(ui, |ui| {
                for part in Part::ALL {
                    let mut on = opts.has(part);
                    ui.checkbox(&mut on, part.label());
                    if part == Part::Matrix && on {
                        // Which dates its cells show.
                        let at = MatrixDates::ALL.iter().position(|d| *d == opts.dates);
                        let labels = MatrixDates::ALL.map(MatrixDates::label);
                        if let Some(i) = segmented(ui, pal, at.unwrap_or(0), &labels) {
                            opts.dates = MatrixDates::ALL[i];
                        }
                    } else if part == Part::ChangeLog && on {
                        ui.horizontal(|ui| {
                            date_bound(ui, pal, "From", &mut opts.from, cx.today, "report_from");
                            date_bound(ui, pal, "To", &mut opts.to, cx.today, "report_to");
                        });
                    } else {
                        about(ui, pal, part.about(), &mut on);
                    }
                    ui.end_row();
                    if on {
                        opts.parts.insert(part);
                    } else {
                        opts.parts.remove(&part);
                    }
                }
            });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let sections: Vec<(Id, String)> = data
                .sections_sorted()
                .into_iter()
                .filter(|s| !s.retired)
                .map(|s| (s.id.clone(), s.name.clone()))
                .collect();
            chip_select(ui, "Section", &mut opts.section, &sections);
            ui.add_space(8.0);
            ui.checkbox(&mut opts.removed, "Include removed staff");
        });
        ui.add_space(8.0);
        let key = (cx.session.revision(), cx.today);
        let found = match &st.cache {
            Some((r, d, o, p)) if (*r, *d) == key && o == opts => *p,
            _ => {
                let p = preview(data, opts, cx.today);
                st.cache = Some((key.0, key.1, opts.clone(), p));
                p
            }
        };
        let problem = opts.problem();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    cx.session.allows(Permission::Report) && problem.is_none(),
                    Button::new("Preview PDF…"),
                )
                .clicked()
            {
                st.popup = Some(ReportPopup::new(cx, opts));
            }
            for (glyph, words, file) in [
                (icon::FILE_XLS, "Export to Excel\u{2026}", FileType::Excel),
                (icon::FILE_PDF, "Export to PDF\u{2026}", FileType::Pdf),
            ] {
                let words = RichText::new(format!("{glyph}  {words}")).color(Color32::WHITE);
                if ui
                    .add_enabled(
                        cx.session.allows(Permission::Report) && problem.is_none(),
                        Button::new(words).fill(pal.accent),
                    )
                    .clicked()
                {
                    export = Some(file);
                }
            }
            ui.add_space(6.0);
            match problem {
                Some(p) => ui.label(RichText::new(p).color(pal.red_fg)),
                None => ui.label(
                    RichText::new(format!(
                        "{} staff \u{b7} {} assessments",
                        found.staff, found.assessments
                    ))
                    .family(medium())
                    .color(pal.muted),
                ),
            };
        });
    });
    if let Some(popup) = &mut st.popup {
        if !cx.session.allows(Permission::Report)
            || opts.problem().is_some()
            || popup.show(ui.ctx(), cx, opts)
        {
            st.popup = None;
        }
    }
    if let Some(file) = export {
        let ext = file.extension();
        let kind = match file {
            FileType::Excel => "Excel workbook",
            FileType::Pdf => "PDF document",
        };
        let name = format!("Competency audit report {}.{ext}", fmt_date(cx.today));
        if let Some(path) = save_dialog(&name, kind, ext) {
            run(cx, &st.opts, &path, file);
        }
    }
}

/// What a part holds, beside its tick box; clicking it ticks too.
fn about(ui: &mut egui::Ui, pal: &Palette, words: &str, on: &mut bool) {
    let label = Label::new(RichText::new(words).color(pal.muted))
        .selectable(false)
        .sense(Sense::click());
    if ui.add(label).clicked() {
        *on = !*on;
    }
}

/// Writes the report; a toast says how it went.
fn run(cx: &mut Ctx, opts: &Options, path: &Path, file: FileType) {
    let user = cx.session.user().to_owned();
    saved(
        cx,
        path,
        export_audit_report(cx.session.data(), opts, &user, cx.now, path, file),
    );
}

fn saved(cx: &mut Ctx, path: &Path, result: Result<(), String>) {
    let msg = match result {
        Ok(()) => format!("Audit report saved to {}", path.display()),
        Err(e) => format!("Couldn't save the report (is it open in another program?): {e}"),
    };
    cx.toasts.push(Toast::new(msg));
}

struct ReportPopup {
    portrait: bool,
    scale: u16,
    pages: Result<Pages, String>,
}

impl ReportPopup {
    fn new(cx: &Ctx, opts: &Options) -> Self {
        Self {
            portrait: false,
            scale: 100,
            pages: pdf_preview(
                cx.session.data(),
                opts,
                cx.session.user(),
                cx.now,
                false,
                100,
            ),
        }
    }

    fn show(&mut self, ctx: &egui::Context, cx: &mut Ctx, opts: &Options) -> bool {
        let mut close = false;
        let response = egui::Modal::new(egui::Id::new("report_preview")).show(ctx, |ui| {
            let size = ctx.content_rect().size() * 0.92;
            ui.set_width(size.x);
            ui.set_height(size.y);
            ui.horizontal_wrapped(|ui| {
                ui.heading("PDF preview");
                ui.separator();
                let old = (self.portrait, self.scale);
                if let Some(i) = segmented(
                    ui,
                    cx.pal,
                    self.portrait as usize,
                    &["Landscape", "Portrait"],
                ) {
                    self.portrait = i == 1;
                }
                ui.label("Scale");
                const SCALES: [u16; 5] = [60, 75, 90, 100, 125];
                let current = SCALES.iter().position(|v| *v == self.scale).unwrap_or(3);
                if let Some(i) =
                    segmented(ui, cx.pal, current, &["60%", "75%", "90%", "100%", "125%"])
                {
                    self.scale = SCALES[i];
                }
                if old != (self.portrait, self.scale) {
                    self.pages = pdf_preview(
                        cx.session.data(),
                        opts,
                        cx.session.user(),
                        cx.now,
                        self.portrait,
                        self.scale,
                    );
                }
                if let Ok(pages) = &self.pages {
                    let count = pages.pages.len();
                    ui.label(if count == 1 {
                        "1 page".to_owned()
                    } else {
                        format!("{count} pages")
                    });
                    if ui.button("Save PDF…").clicked() {
                        let name = format!("Competency audit report {}.pdf", fmt_date(cx.today));
                        if let Some(path) = save_dialog(&name, "PDF document", "pdf") {
                            let result = pages.save(&path);
                            close = result.is_ok();
                            saved(cx, &path, result);
                        }
                    }
                }
                close |= ui.button("Close").clicked();
            });
            ui.separator();
            match &self.pages {
                Err(error) => {
                    ui.colored_label(cx.pal.red_fg, error);
                }
                Ok(pages) => {
                    let width = (ui.available_width() - 22.0).min(1450.0);
                    let zoom = width / pages.width;
                    let height = pages.height * zoom;
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show_rows(ui, height, pages.pages.len(), |ui, range| {
                            for i in range {
                                let (row, _) = ui.allocate_exact_size(
                                    egui::vec2(ui.available_width(), height),
                                    Sense::hover(),
                                );
                                let rect = egui::Rect::from_center_size(
                                    row.center(),
                                    egui::vec2(width, height),
                                );
                                paint_page(ui, rect, zoom, &pages.pages[i]);
                            }
                        });
                }
            }
        });
        close || response.should_close()
    }
}

fn paint_page(ui: &egui::Ui, rect: egui::Rect, zoom: f32, steps: &[Step]) {
    let painter = ui.painter_at(rect);
    let at = |x: f32, y: f32| rect.min + egui::vec2(x, y) * zoom;
    let rgb = |c: u32| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
    let rule = egui::Stroke::new(0.6 * zoom, rgb(RULE));
    painter.rect_filled(rect, 0.0, Color32::WHITE);
    for step in steps {
        match *step {
            Step::Box { x, y, w, h, fill } => {
                painter.rect(
                    egui::Rect::from_min_max(at(x, y), at(x + w, y + h)),
                    0.0,
                    fill.map_or(Color32::TRANSPARENT, rgb),
                    rule,
                    egui::StrokeKind::Middle,
                );
            }
            Step::Line { x, y, w } => {
                painter.line_segment([at(x, y), at(x + w, y)], rule);
            }
            Step::Text {
                x,
                y,
                size,
                color,
                face,
                ref text,
            } => {
                let family = match face {
                    Face::Regular => egui::FontFamily::Proportional,
                    Face::Medium => medium(),
                    Face::Serif => crate::ui::theme::serif(),
                };
                painter.text(
                    at(x, y - size * 0.86),
                    egui::Align2::LEFT_TOP,
                    text,
                    egui::FontId::new(size * zoom, family),
                    rgb(color),
                );
            }
            Step::PageOf { .. } => unreachable!("resolved during pagination"),
        }
    }
}
