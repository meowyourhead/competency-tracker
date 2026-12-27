//! Tour targets are collected during layout, including wrapped and scrolled controls.
use super::{app::Page, theme::Palette};
use egui::{
    pos2, vec2, Align, Align2, Color32, Context, Frame, Id, Modal, Rect, Stroke, StrokeKind, Ui,
};

#[derive(Clone)]
struct Target {
    rect: Rect,
    title: &'static str,
    tip: &'static str,
}
#[derive(Clone, Default)]
struct Tour {
    index: usize,
    targets: Vec<Target>,
    search: Option<Rect>,
}

fn key() -> Id {
    Id::new("tour_targets")
}

pub fn begin(ctx: &Context, index: Option<usize>) {
    if let Some(index) = index {
        ctx.data_mut(|d| {
            d.insert_temp(
                key(),
                Tour {
                    index,
                    targets: vec![],
                    search: None,
                },
            )
        });
    }
}

pub fn search(ui: &Ui, rect: Rect) {
    ui.data_mut(|d| {
        if let Some(mut tour) = d.remove_temp::<Tour>(key()) {
            tour.search = Some(rect);
            d.insert_temp(key(), tour);
        }
    });
}

pub fn mark(ui: &Ui, mut rect: Rect, title: &'static str, tip: &'static str) {
    if !rect.is_positive() {
        return;
    }
    rect.max.y = rect
        .bottom()
        .min(rect.top() + ui.ctx().content_rect().height() * 0.4);
    let clip = ui.clip_rect();
    let active = ui.data_mut(|d| {
        let Some(mut tour) = d.remove_temp::<Tour>(key()) else {
            return false;
        };
        let active = tour.index == tour.targets.len();
        tour.targets.push(Target {
            rect: rect.intersect(clip),
            title,
            tip,
        });
        d.insert_temp(key(), tour);
        active
    });
    if active && !clip.contains_rect(rect) {
        ui.scroll_to_rect(rect, Some(Align::Center));
    }
}

pub fn strip(ui: &Ui, top: f32, title: &'static str, tip: &'static str) {
    mark(
        ui,
        Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.cursor().top()),
        title,
        tip,
    );
}

// Prefer the nearest free edge. Wide toolbar targets get a card below or above.
fn place(screen: Rect, hole: Rect, size: egui::Vec2) -> Rect {
    let bounds = screen.shrink(10.);
    let gap = 16.;
    let dx = (hole.width() + size.x) * 0.5 + gap;
    let dy = (hole.height() + size.y) * 0.5 + gap;
    let candidates = [vec2(0., dy), vec2(0., -dy), vec2(dx, 0.), vec2(-dx, 0.)];
    let mut best = Rect::NOTHING;
    let mut overlap = f32::INFINITY;
    for offset in candidates {
        let origin = hole.center() + offset - size * 0.5;
        let rect = Rect::from_min_size(origin.min(bounds.max - size).max(bounds.min), size);
        let score = rect.expand(gap - 0.5).intersect(hole);
        if !score.is_positive() {
            return rect;
        }
        if score.area() < overlap {
            best = rect;
            overlap = score.area();
        }
    }
    best
}

fn pointer(p: &egui::Painter, card: Rect, hole: Rect, color: Color32) {
    let c = hole.center();
    let x = c.x.clamp(card.left() + 20., card.right() - 20.);
    let y = c.y.clamp(card.top() + 20., card.bottom() - 20.);
    let (base, dir) = if card.top() > hole.bottom() {
        (pos2(x, card.top()), vec2(0., -1.))
    } else if card.bottom() < hole.top() {
        (pos2(x, card.bottom()), vec2(0., 1.))
    } else if card.left() > hole.right() {
        (pos2(card.left(), y), vec2(-1., 0.))
    } else if card.right() < hole.left() {
        (pos2(card.right(), y), vec2(1., 0.))
    } else {
        return;
    };
    let side = vec2(dir.y, -dir.x) * 8.;
    p.add(egui::Shape::convex_polygon(
        vec![base - side, base + dir * 9., base + side],
        color,
        Stroke::NONE,
    ));
}

pub fn finish(ctx: &Context, page: Page, index: &mut Option<usize>, pal: &Palette) {
    let Some(mut tour) = ctx.data_mut(|d| d.remove_temp::<Tour>(key())) else {
        return;
    };
    if let Some(rect) = tour.search {
        tour.targets.push(Target {
            rect,
            title: "Search anywhere",
            tip: "Press Ctrl+K to find a person, section or test. Choose a result to jump to it.",
        });
    }
    if index.is_none() || tour.targets.is_empty() {
        *index = None;
        return;
    }
    let screen = ctx.content_rect();
    let count = tour.targets.len();
    tour.index = tour.index.min(count - 1);
    let target = &tour.targets[tour.index];
    let visible = target.rect.is_positive();
    let hole = if visible {
        target.rect.expand(4.).intersect(screen)
    } else {
        Rect::from_center_size(screen.center(), vec2(1., 1.))
    };
    let id = Id::new("page_tour");
    let width = 364f32.min(screen.width() - 56.).max(180.);
    let measured = id.with("size");
    let last = ctx
        .data(|d| d.get_temp::<egui::Vec2>(measured))
        .unwrap_or(vec2(width + 34., 192.));
    let card = place(screen, hole, vec2(width + 34., last.y));
    let mut next = tour.index;
    let mut exit = false;
    let response = Modal::new(id)
        .area(
            Modal::default_area(id)
                .anchor(Align2::LEFT_TOP, card.min - screen.min)
                .constrain(false),
        )
        .backdrop_color(Color32::TRANSPARENT)
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            let p = ctx.layer_painter(ui.layer_id());
            for region in [
                Rect::from_min_max(screen.min, pos2(screen.right(), hole.top())),
                Rect::from_min_max(pos2(screen.left(), hole.bottom()), screen.max),
                Rect::from_min_max(pos2(screen.left(), hole.top()), hole.left_bottom()),
                Rect::from_min_max(hole.right_top(), pos2(screen.right(), hole.bottom())),
            ] {
                p.rect_filled(region, 0, Color32::from_black_alpha(184));
            }
            p.rect_stroke(
                hole,
                5,
                Stroke::new(2., Color32::WHITE),
                StrokeKind::Outside,
            );
            let fill = ui.visuals().window_fill;
            let popup = Frame::popup(ui.style())
                .fill(fill)
                .inner_margin(16.)
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            pal.muted,
                            format!("{}   {} / {}", page.label(), tour.index + 1, count),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            exit = super::widgets::action_button(
                                ui,
                                egui_phosphor::regular::X,
                                "End tour",
                            )
                            .clicked()
                        });
                    });
                    let (track, _) = ui.allocate_exact_size(vec2(width, 3.), egui::Sense::hover());
                    ui.painter().rect_filled(track, 2, pal.border);
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            track.min,
                            vec2(width * (tour.index + 1) as f32 / count as f32, 3.),
                        ),
                        2,
                        pal.accent,
                    );
                    ui.label(super::theme::subheading(target.title).color(pal.text));
                    ui.label(
                        egui::RichText::new(target.tip)
                            .family(super::theme::text_serif())
                            .size(15.)
                            .color(pal.text),
                    );
                    ui.add_space(5.);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(next > 0, egui::Button::new("Previous"))
                            .clicked()
                        {
                            next -= 1;
                        }
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let label = if tour.index + 1 == count {
                                "Finish"
                            } else {
                                "Next"
                            };
                            if ui
                                .add(
                                    egui::Button::new(egui::RichText::new(label).color(pal.bg))
                                        .fill(pal.text)
                                        .min_size(vec2(90., 30.)),
                                )
                                .clicked()
                            {
                                next += 1;
                            }
                        });
                    });
                })
                .response
                .rect;
            if visible {
                pointer(&p, popup, hole, fill);
            }
            if (last.y - popup.height()).abs() > 0.5 {
                ctx.data_mut(|d| d.insert_temp(measured, popup.size()));
                ctx.request_repaint();
            }
        });
    if exit || response.should_close() || next >= count {
        *index = None;
    } else {
        *index = Some(next);
    }
    if *index != Some(tour.index) {
        ctx.request_repaint();
    }
}
