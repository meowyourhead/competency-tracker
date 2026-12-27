//! A small original pixel landscape for the spare space under navigation.
use egui::{pos2, vec2, Color32, ColorImage, Rect, Ui};
const W: usize = 72;
const H: usize = 96;

fn scene(night: bool) -> ColorImage {
    let mut img = ColorImage::filled([W, H], Color32::TRANSPARENT);
    let mut block = |x: i32, y: i32, w: i32, h: i32, day: u32, dusk: u32| {
        let c = if night { dusk } else { day };
        let ink = Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
        for j in y.max(0)..(y + h).min(H as i32) {
            for i in x.max(0)..(x + w).min(W as i32) {
                img[(i as usize, j as usize)] = ink;
            }
        }
    };
    // Sky bands, sun or crescent, and distant ridges.
    for (y, day, dusk) in [
        (0, 0x56baf4, 0x19194a),
        (12, 0x7ed6ff, 0x2f2962),
        (22, 0x9eeaff, 0x514580),
        (30, 0xffebad, 0x99628e),
    ] {
        block(0, y, 72, 96, day, dusk);
    }
    for (x, y) in [
        (5, 4),
        (19, 16),
        (33, 6),
        (42, 13),
        (64, 2),
        (69, 17),
        (12, 10),
        (39, 20),
        (24, 2),
    ] {
        if night {
            block(x, y, 1, 1, 0, 0xffecab);
        }
    }
    for (i, r) in [2, 4, 5, 5, 6, 6, 6, 5, 5, 4, 2].into_iter().enumerate() {
        block(54 - r, 5 + i as i32, 2 * r, 1, 0xfff399, 0xffedb7);
        if night {
            block(
                57 - r,
                4 + i as i32,
                2 * r,
                1,
                0,
                if i < 8 { 0x19194a } else { 0x2f2962 },
            );
        }
    }
    for (x, y) in [(4, 13), (24, 7), (39, 22)] {
        for (dx, dy, w) in [(0, 0, 19), (4, -2, 11), (6, -4, 6)] {
            block(x + dx, y + dy, w, 2, 0xfff9dd, 0x454078);
        }
    }
    for x in 0i32..72 {
        let peak = (x - 19).abs().min((x - 62).abs() + 6);
        let y = 21 + peak * 3 / 4;
        block(x, y, 1, 40, 0x6096b8, 0x413974);
        if peak < 6 {
            block(x, y, 1, 4 - peak / 2, 0xecffff, 0x968fc3);
        }
        let y = 34 + (x - 35).abs().min((x - 4).abs()) / 2;
        block(x, y, 1, 26, 0x44928b, 0x253465);
        let y = 48 + (x - 50).abs() / 7;
        block(x, y, 1, 48, 0x83bc39, 0x294054);
        block(x, y, 1, 3, 0xb2d943, 0x476178);
    }
    // Dirt lane, scattered grass, two split-rail fences.
    for y in 0..30 {
        let left = 43 + y / 3 - y * y / 32;
        block(left, 66 + y, 6 + y / 2, 1, 0xf2bb61, 0x826072);
        block(left, 66 + y, 2, 1, 0xcf8a3c, 0x654e69);
    }
    for i in 0..72 {
        let x = (i * 37 + 7) % 72;
        let y = 55 + (i * 19 + i * i) % 40;
        let k = y - 66;
        if x < 43 + k / 3 - k * k / 32 || x > 50 + k / 3 - k * k / 32 + k / 2 {
            block(x, y, 2, 1, 0xc5db42, 0x416961);
            block(x + 1, y - 1, 1, 1, 0x538934, 0x192e43);
        }
    }
    for (x, w) in [(0, 33), (57, 15)] {
        block(x, 75, w, 3, 0x7a3720, 0x311d37);
        block(x, 75, w, 1, 0xeba24e, 0xa26453);
        for i in (0..w).step_by(9) {
            block(x + i, 72, 4, 9, 0x71351e, 0x301d38);
            block(x + i + 1, 72, 2, 7, 0xd27a37, 0x774451);
            block(x + i, 72, 4, 1, 0xffc263, 0xc78252);
        }
    }
    // Timber farmhouse with a brick chimney, stepped roof and lit windows.
    block(32, 51, 27, 19, 0x662d24, 0x291932);
    block(34, 52, 23, 16, 0xffcb6e, 0xb96442);
    for y in [56, 60, 64] {
        block(34, y, 23, 1, 0xde9340, 0x844149);
    }
    block(51, 38, 5, 12, 0x80352a, 0x251631);
    block(50, 37, 7, 3, 0xb95025, 0x70304c);
    for i in 0..13 {
        block(42 - i, 41 + i, 7 + 2 * i, 3, 0x63202a, 0x24162c);
        block(
            43 - i,
            41 + i,
            5 + 2 * i,
            1,
            if i % 3 == 0 { 0xff8633 } else { 0xc83c22 },
            if i % 3 == 0 { 0x984456 } else { 0x562445 },
        );
    }
    block(42, 58, 7, 12, 0x763b21, 0x391f36);
    block(47, 64, 1, 1, 0xffce39, 0xffce39);
    for x in [35, 50] {
        block(x, 58, 6, 6, 0x703526, 0x5d2927);
        block(x + 1, 59, 4, 4, 0x88dbed, 0xffda53);
        block(x + 3, 59, 1, 4, 0xffeb9c, 0xeb862f);
    }
    // Layered spruce silhouettes.
    for (x, y, r) in [
        (4, 55, 7),
        (26, 56, 6),
        (67, 64, 8),
        (14, 73, 12),
        (-2, 86, 11),
        (70, 93, 10),
    ] {
        block(x - 2, y - 12, 4, 13, 0x6d3422, 0x291733);
        for j in 0..3 {
            let a = r - j * 2;
            for k in 0..a {
                let top = y - 6 - j * r / 2 - k * 2;
                block(x - a + k, top, 2 * (a - k) + 1, 3, 0x15553b, 0x101c34);
                block(x - a + k + 1, top, a - k, 2, 0x4d9627, 0x205051);
                block(x - a + k + 1, top, 1, 1, 0xb3ce42, 0x397577);
            }
        }
    }
    for (x, y) in [(17, 86), (24, 89), (56, 84), (60, 88), (7, 91)] {
        block(x, y, 1, 4, 0x346224, 0x315652);
        block(x - 1, y, 3, 2, 0xf65636, 0xffb33b);
        block(x, y, 1, 1, 0xffed90, 0xfff2ac);
    }
    img
}

pub fn landscape(ui: &Ui, night: bool) {
    let width = ui.available_width();
    let height = (width * H as f32 / W as f32).min(ui.available_height() - 56.);
    if height < 50. {
        return;
    }
    let id = egui::Id::new(("valley_scene", night));
    let cached = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(id));
    let texture = cached.unwrap_or_else(|| {
        let handle = ui
            .ctx()
            .load_texture("farm", scene(night), egui::TextureOptions::NEAREST);
        ui.ctx().data_mut(|d| d.insert_temp(id, handle.clone()));
        handle
    });
    let bottom = ui.max_rect().bottom() - 48.;
    let rect = Rect::from_min_size(
        pos2(ui.max_rect().left(), bottom - height),
        vec2(width, height),
    );
    let p = ui.painter();
    p.rect_filled(rect.expand(5.), 3, Color32::from_rgb(94, 42, 22));
    p.rect_filled(rect.expand(3.), 2, Color32::from_rgb(229, 139, 57));
    p.rect_filled(rect.expand(1.), 0, Color32::from_rgb(93, 39, 24));
    p.image(
        texture.id(),
        rect,
        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
        Color32::WHITE,
    );
}

/// Layered plank edges and square brass fasteners, drawn in whole pixels.
pub fn trim(p: &egui::Painter, rect: Rect) {
    let dark = Color32::from_rgb(104, 45, 24);
    let gold = Color32::from_rgb(255, 211, 103);
    let wood = Color32::from_rgb(202, 100, 37);
    p.rect_stroke(
        rect,
        3,
        egui::Stroke::new(2., dark),
        egui::StrokeKind::Inside,
    );
    p.rect_stroke(
        rect.shrink(2.),
        2,
        egui::Stroke::new(2., wood),
        egui::StrokeKind::Inside,
    );
    p.hline(
        rect.shrink(4.).x_range(),
        rect.top() + 3.,
        egui::Stroke::new(1., gold),
    );
    let corners = rect.shrink(5.);
    for center in [
        corners.left_top(),
        corners.right_top(),
        corners.left_bottom(),
        corners.right_bottom(),
    ] {
        p.rect_filled(Rect::from_center_size(center, vec2(5., 5.)), 0, dark);
        p.rect_filled(Rect::from_center_size(center, vec2(3., 3.)), 0, gold);
    }
}

pub fn plank(
    p: &egui::Painter,
    rect: Rect,
    pal: &super::theme::Palette,
    active: bool,
    hover: bool,
) {
    let surface = if active {
        pal.card
    } else if hover {
        pal.bg
    } else {
        pal.sidebar
    };
    p.rect_filled(
        rect.translate(vec2(0., 2.)),
        3,
        Color32::from_rgb(80, 35, 27),
    );
    p.rect_filled(rect, 3, surface);
    trim(p, rect);
    if active {
        let tip = rect.left_center() + vec2(4., 0.);
        for i in 0..6 {
            let h = (6 - i) as f32;
            p.rect_filled(
                Rect::from_center_size(tip + vec2(i as f32, 0.), vec2(1., h * 2.)),
                0,
                pal.accent,
            );
        }
    }
}
