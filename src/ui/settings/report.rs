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
use crate::report::pdf::{Face, Print, Proof, Step};
use crate::report::{export_audit_report, preview, FileType, MatrixDates, Options, Part, Preview};
use crate::ui::app::{Ctx, Toast};
use crate::ui::audit::date_bound;
use crate::ui::theme::{medium, Palette};
use crate::ui::widgets::{chip_select, segmented};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Zoom {
    #[default]
    Page,
    Width,
    Percent(u16),
}

#[derive(Default)]
pub(super) struct ReportTab {
    opts: Options,
    print: Print,
    proof: Option<(u64, Proof)>,
    prepared_at: Option<crate::model::Ts>,
    page: usize,
    zoom: Zoom,
    width_percent: u16,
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
    let mut preview_requested = false;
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
                    Button::new("Preview report"),
                )
                .clicked()
            {
                preview_requested = true;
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
    if !cx.session.allows(Permission::Report) {
        st.proof = None;
        return;
    }
    if preview_requested
        || st
            .proof
            .as_ref()
            .is_some_and(|(rev, _)| *rev != cx.session.revision())
    {
        st.page = 0;
        refresh_proof(cx, st);
    }
    if st.proof.is_some() {
        export = proof_dialog(ui.ctx(), cx, st);
    }
    if let Some(file) = export {
        let ext = file.extension();
        let kind = match file {
            FileType::Excel => "Excel workbook",
            FileType::Pdf => "PDF document",
        };
        let name = format!("Competency audit report {}.{ext}", fmt_date(cx.today));
        if let Some(path) = save_dialog(&name, kind, ext) {
            run(cx, st, &path, file);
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
fn run(cx: &mut Ctx, st: &ReportTab, path: &Path, file: FileType) {
    let user = cx.session.user().to_owned();
    let result = match file {
        FileType::Pdf => match &st.proof {
            Some((_, proof)) => proof.save(path),
            None => {
                crate::report::prepare_pdf(cx.session.data(), &st.opts, &user, cx.now, st.print)
                    .and_then(|p| p.save(path))
            }
        },
        FileType::Excel if st.proof.is_some() || st.print != Print::default() => {
            let stamp = if st.proof.is_some() {
                st.prepared_at.unwrap_or(cx.now)
            } else {
                cx.now
            };
            crate::report::print_excel(cx.session.data(), &st.opts, &user, stamp, path, st.print)
        }
        FileType::Excel => {
            export_audit_report(cx.session.data(), &st.opts, &user, cx.now, path, file)
        }
    };
    let msg = match result {
        Ok(()) => format!("Audit report saved to {}", path.display()),
        Err(e) => format!("Couldn't save the report (is it open in another program?): {e}"),
    };
    cx.toasts.push(Toast::new(msg));
}

fn refresh_proof(cx: &mut Ctx, st: &mut ReportTab) {
    st.prepared_at = Some(cx.now);
    st.proof = match crate::report::prepare_pdf(
        cx.session.data(),
        &st.opts,
        cx.session.user(),
        cx.now,
        st.print,
    ) {
        Ok(proof) if !proof.pages.is_empty() => Some((cx.session.revision(), proof)),
        Ok(_) => {
            cx.toasts.push(Toast::new("No pages to preview"));
            None
        }
        Err(e) => {
            cx.toasts.push(Toast::new(e));
            None
        }
    };
}

fn proof_dialog(ctx: &egui::Context, cx: &mut Ctx, st: &mut ReportTab) -> Option<FileType> {
    // Reserve real vertical space even during the modal's first sizing pass.
    let size = ctx.content_rect().size() - egui::vec2(52., 48.);
    let mut save = None;
    let mut close = false;
    // Anchor to the current viewport, avoiding a frame of stale centering after resize.
    let id = egui::Id::new("report_proof");
    let area = egui::Modal::default_area(id)
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(15., 13.))
        .constrain(false);
    let modal = egui::Modal::new(id).area(area).show(ctx, |ui| {
        ui.set_width(size.x);
        ui.set_height(size.y);
        ui.horizontal_wrapped(|ui| {
            ui.strong("Audit report preview");
            let count = st.proof.as_ref().map_or(1, |(_, proof)| proof.pages.len());
            if ui
                .add_enabled(st.page > 0, Button::new("Previous page"))
                .clicked()
            {
                st.page -= 1;
            }
            ui.label(format!("Page {} of {count}", st.page + 1));
            if ui
                .add_enabled(st.page + 1 < count, Button::new("Next page"))
                .clicked()
            {
                st.page += 1;
            }
            ui.separator();
            if ui.button("Save PDF").clicked() {
                save = Some(FileType::Pdf);
            }
            if ui
                .button("Save Excel")
                .on_hover_text(
                    "Same report and print settings. Excel paginates each worksheet separately.",
                )
                .clicked()
            {
                save = Some(FileType::Excel);
            }
            close = ui.button("Close preview").clicked();
        });
        let before = st.print;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut st.print.portrait, false, "Landscape");
            ui.selectable_value(&mut st.print.portrait, true, "Portrait");
            ui.label("Print scale");
            ui.add(
                egui::Slider::new(&mut st.print.percent, 70..=125)
                    .step_by(5.)
                    .suffix("%"),
            );
            if ui.button("Reset scale").clicked() {
                st.print.percent = 100;
            }
            ui.separator();
            ui.label("Preview zoom")
                .on_hover_text("100% fits the entire page. Zoom only affects the preview.");
            ui.selectable_value(&mut st.zoom, Zoom::Page, "Fit page");
            ui.selectable_value(&mut st.zoom, Zoom::Width, "Fit width");
            let mut percent = match st.zoom {
                Zoom::Page => 100,
                Zoom::Width => st.width_percent.clamp(100, 400),
                Zoom::Percent(value) => value,
            };
            let old = percent;
            if ui
                .add_enabled(percent > 25, Button::new("\u{2212}"))
                .on_hover_text("Zoom out")
                .clicked()
            {
                percent = (percent - 10).max(25);
            }
            ui.add(
                egui::DragValue::new(&mut percent)
                    .range(25..=400)
                    .suffix("%"),
            )
            .on_hover_text("Drag or type a zoom percentage");
            if ui
                .add_enabled(percent < 400, Button::new("+"))
                .on_hover_text("Zoom in")
                .clicked()
            {
                percent = (percent + 10).min(400);
            }
            if old != percent {
                st.zoom = Zoom::Percent(percent);
            }
        });
        if before != st.print {
            refresh_proof(cx, st);
        }
        let Some((_, proof)) = &st.proof else { return };
        let count = proof.pages.len();
        st.page = st.page.min(count - 1);
        let area = egui::vec2(size.x - 32., (ui.available_height() - 14.).max(80.));
        let width = area.x / proof.width;
        let page_fit = width.min(area.y / proof.height);
        st.width_percent = (100. * width / page_fit).round() as u16;
        let z = match st.zoom {
            Zoom::Page => page_fit,
            Zoom::Width => width,
            Zoom::Percent(p) => page_fit * f32::from(p) / 100.,
        };
        let paper = egui::vec2(proof.width, proof.height) * z;
        egui::Frame::new()
            .fill(cx.pal.sidebar)
            .inner_margin(6.)
            .show(ui, |ui| {
                egui::ScrollArea::both()
                    .id_salt(("paper", st.page, st.zoom, st.print.portrait))
                    .min_scrolled_height(area.y)
                    .max_height(area.y)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let (rect, _) = ui.allocate_exact_size(area.max(paper), Sense::hover());
                        let page = egui::Rect::from_center_size(rect.center(), paper);
                        let p = ui.painter_at(page);
                        p.rect_filled(page, 0, Color32::WHITE);
                        let pos = |x, y| page.min + egui::vec2(x, y) * z;
                        let color = |rgb: u32| {
                            Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
                        };
                        let stroke = egui::Stroke::new(0.75, color(0xD9D6CC));
                        for step in &proof.pages[st.page] {
                            match *step {
                                Step::Box { x, y, w, h, fill } => {
                                    p.rect(
                                        egui::Rect::from_min_max(pos(x, y), pos(x + w, y + h)),
                                        0,
                                        fill.map(color).unwrap_or(Color32::TRANSPARENT),
                                        stroke,
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                Step::Line { x, y, w } => {
                                    p.line_segment([pos(x, y), pos(x + w, y)], stroke);
                                }
                                Step::Text {
                                    x,
                                    y,
                                    size,
                                    color: ink,
                                    ref text,
                                    face,
                                } => {
                                    let family = match face {
                                        Face::Regular => egui::FontFamily::Proportional,
                                        Face::Medium => medium(),
                                        Face::Serif => {
                                            egui::FontFamily::Name("report-serif".into())
                                        }
                                    };
                                    p.text(
                                        pos(x, y - size * 0.35),
                                        egui::Align2::LEFT_CENTER,
                                        text,
                                        egui::FontId::new(size * z, family),
                                        color(ink),
                                    );
                                }
                                Step::PageOf { .. } => unreachable!("resolved during pagination"),
                            }
                        }
                    });
            });
    });
    if close || modal.should_close() {
        st.proof = None;
    }
    save
}
