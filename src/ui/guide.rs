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
    let top = hole.center().y > screen.center().y;
    let anchor = if top {
        Align2::CENTER_TOP
    } else {
        Align2::CENTER_BOTTOM
    };
    let delta = if top { 16. } else { -16. };
    let id = Id::new("page_tour");
    let mut next = tour.index;
    let mut exit = false;
    let response = Modal::new(id)
        .area(Modal::default_area(id).anchor(anchor, vec2(0., delta)))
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
                p.rect_filled(region, 0, Color32::from_black_alpha(207));
            }
            p.rect_stroke(
                hole,
                5,
                Stroke::new(2., Color32::WHITE),
                StrokeKind::Outside,
            );
            Frame::popup(ui.style()).inner_margin(16.).show(ui, |ui| {
                ui.set_width(360f32.min(screen.width() - 52.));
                ui.horizontal(|ui| {
                    ui.colored_label(
                        pal.muted,
                        format!("{}   {} / {}", page.label(), tour.index + 1, count),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        exit = ui.button("End tour").clicked()
                    });
                });
                ui.heading(target.title);
                ui.label(target.tip);
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(next > 0, egui::Button::new("Previous"))
                        .clicked()
                    {
                        next -= 1;
                    }
                    if ui
                        .button(if tour.index + 1 == count {
                            "Finish"
                        } else {
                            "Next"
                        })
                        .clicked()
                    {
                        next += 1;
                    }
                });
            });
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
