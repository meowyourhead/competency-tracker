use super::card;
use crate::model::{default_permissions, Permission, Permissions};
use crate::ui::app::{Ctx, Toast};
use crate::ui::theme::{medium, Palette};
use egui::{pos2, vec2, Align2, Button, FontId, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui};

#[derive(Default)]
pub(super) struct AdminTab {
    password: String,
    editor: Option<AccountEditor>,
    draft: Option<(Permissions, Permissions)>,
}

pub(super) fn preferred_width(ui: &Ui, pal: &Palette) -> f32 {
    // Size both cards to the longest action and two compact role columns.
    let font = egui::TextStyle::Body.resolve(ui.style());
    let longest = Permission::ALL
        .iter()
        .map(|(_, name)| {
            ui.painter()
                .layout_no_wrap((*name).into(), font.clone(), pal.text)
                .size()
                .x
        })
        .fold(0f32, f32::max);
    (longest.ceil() + 24. + 2. * 112. + 38.).min(ui.available_width())
}

pub(super) fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut AdminTab) {
    card(ui, cx.pal, "Admin mode", |ui| {
        if cx.session.is_admin() {
            let registered = cx.session.remembered_admin();
            let available = cx.session.account().is_some();
            if let Some(account) = cx.session.account() {
                ui.horizontal_wrapped(|ui| {
                    egui::Frame::new()
                        .fill(cx.pal.green_bg)
                        .corner_radius(7)
                        .inner_margin(egui::Margin::symmetric(9, 4))
                        .show(ui, |ui| {
                            ui.colored_label(cx.pal.green_fg, "Admin active");
                        });
                    ui.strong(account);
                    ui.weak(if registered {
                        "Automatic access"
                    } else {
                        "This session only"
                    });
                });
            } else {
                ui.label(
                    "Windows account unavailable. Admin access lasts for this editing session.",
                );
            }
            ui.horizontal_wrapped(|ui| {
                if available {
                    let label = if registered {
                        "Remove my automatic admin access"
                    } else {
                        "Add current user as admin"
                    };
                    if ui
                        .button(label)
                        .on_hover_text(
                            "Remembered accounts have admin access each time they start editing.",
                        )
                        .clicked()
                        && cx.session.remember_current_admin(cx.now, !registered)
                    {
                        cx.toasts.push(Toast::new(if registered {
                            "Automatic access removed"
                        } else {
                            "Admin account saved"
                        }));
                    }
                }
                if ui
                    .button("Lock admin mode")
                    .on_hover_text("End admin access for this session")
                    .clicked()
                {
                    cx.session.lock_admin();
                }
            });
            return;
        }
        ui.weak("Unlock full access for this editing session.");
        ui.add_enabled_ui(cx.session.is_editing(), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Admin password");
                let field = ui.add(
                    TextEdit::singleline(&mut st.password)
                        .margin(crate::ui::widgets::FIELD_MARGIN)
                        .password(true),
                );
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui
                    .add_enabled(!st.password.is_empty(), Button::new("Unlock admin mode"))
                    .clicked()
                    || enter
                {
                    let ok = cx.session.unlock_admin(&std::mem::take(&mut st.password));
                    cx.toasts.push(Toast::new(if ok {
                        "Admin mode unlocked"
                    } else {
                        "Incorrect password"
                    }));
                }
            });
        });
    });
    let admin = cx.session.is_admin();
    if admin {
        accounts(ui, cx, &mut st.editor);
    } else {
        st.editor = None;
    }
    let saved = &cx.session.data().user_permissions;
    if !admin || st.draft.as_ref().is_none_or(|(base, _)| base != saved) {
        st.draft = Some((saved.clone(), saved.clone()));
    }
    let (base, draft) = st.draft.as_mut().unwrap();
    let save = card(ui, cx.pal, "Permissions", |ui| {
        if admin {
            ui.label(
                "Select the actions standard users can perform. Admins always have full access.",
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("View only").clicked() {
                    draft.clear();
                }
                if ui.button("Restore defaults").clicked() {
                    *draft = default_permissions();
                }
                if ui.button("Allow all listed actions").clicked() {
                    *draft = Permission::ALL.iter().map(|(p, _)| *p).collect();
                }
            });
        } else {
            ui.label(
                "Admins have full access. Unlock admin mode to change standard user permissions.",
            );
        }
        ui.add_space(6.);
        let top = ui.cursor().top();
        matrix(ui, cx.pal, draft, admin);
        super::super::guide::strip(ui, top, "Compare permissions",
            "A tick means access is granted. In admin mode, select a standard user permission to change it, then choose Save permissions.");
        if !admin {
            return false;
        }
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            let save = ui
                .add_enabled(
                    draft != base,
                    Button::new(egui::RichText::new("Save permissions").color(cx.pal.green_fg))
                        .fill(cx.pal.green_bg),
                )
                .clicked();
            if ui
                .add_enabled(draft != base, Button::new("Cancel changes"))
                .clicked()
            {
                draft.clone_from(base);
            }
            save
        })
        .inner
    });
    if save && cx.session.set_user_permissions(cx.now, draft.clone()) {
        cx.toasts
            .push(Toast::new("Standard user permissions saved"));
    }
}

fn matrix(ui: &mut Ui, pal: &Palette, draft: &mut Permissions, admin: bool) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        let width = ui.available_width();
        let col = 112f32.min(width * 0.30);
        let label_w = width - col * 2.;
        let stroke = Stroke::new(1., pal.border);
        let (head, _) = ui.allocate_exact_size(vec2(width, 38.), Sense::hover());
        let x = head.left() + label_w;
        let a = x + col * 0.5;
        let b = a + col;
        ui.painter().rect_filled(
            head,
            egui::CornerRadius {
                nw: 8,
                ne: 8,
                ..Default::default()
            },
            pal.sidebar,
        );
        for (at, align, text) in [
            (head.left() + 12., Align2::LEFT_CENTER, "Function"),
            (
                a,
                Align2::CENTER_CENTER,
                if col < 106. {
                    "Standard"
                } else {
                    "Standard user"
                },
            ),
            (b, Align2::CENTER_CENTER, "Admin"),
        ] {
            ui.painter().text(
                pos2(at, head.center().y),
                align,
                text,
                FontId::new(13., medium()),
                pal.text,
            );
        }
        let rows = Permission::ALL
            .iter()
            .map(|&(p, l)| (Some(p), l))
            .chain([(None, "Manage admin access and permissions")]);
        for (perm, label) in rows {
            let section = match perm {
                Some(Permission::Complete) => Some("Competency records"),
                Some(Permission::Assign) => Some("Personnel and assignments"),
                Some(Permission::Export) => Some("Reports and exports"),
                Some(Permission::Sections) => Some("Settings and administration"),
                _ => None,
            };
            if let Some(title) = section {
                let (band, _) = ui.allocate_exact_size(vec2(width, 28.), Sense::hover());
                ui.painter()
                    .rect_filled(band, 0, pal.accent.gamma_multiply(0.08));
                // Repeat role labels when the main header has scrolled away.
                if head.top() < ui.clip_rect().top() && label_w >= 200. {
                    for (center, title) in [(a, "Standard"), (b, "Admin")] {
                        ui.painter().text(
                            pos2(center, band.center().y),
                            Align2::CENTER_CENTER,
                            title,
                            FontId::new(12., medium()),
                            pal.muted,
                        );
                    }
                }
                ui.painter().text(
                    band.left_center() + vec2(12., 0.),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::new(12., medium()),
                    pal.text,
                );
            }
            let font = egui::TextStyle::Body.resolve(ui.style());
            let wrap = (label_w - 24.).max(1.);
            let h = (ui
                .painter()
                .layout(label.into(), font, pal.text, wrap)
                .size()
                .y
                + 12.)
                .max(34.);
            let (row, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
            let editable = admin && perm.is_some();
            let on = perm.is_some_and(|p| draft.contains(&p));
            let y = row.center().y;
            if ui.rect_contains_pointer(row) {
                ui.painter()
                    .rect_filled(row, 0, pal.accent.gamma_multiply(0.06));
            }
            let mut cell = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(Rect::from_min_size(row.min + vec2(12., 0.), vec2(wrap, h)))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            let name = cell.add(egui::Label::new(label).wrap().sense(if editable {
                Sense::click()
            } else {
                Sense::hover()
            }));
            for (cx, allowed, role, enabled) in [
                (a, on, "Standard user", editable),
                (b, true, "Admin", false),
            ] {
                let hit = Rect::from_center_size(pos2(cx, y), vec2(col - 2., h - 2.));
                let mut resp = ui.interact(
                    hit,
                    ui.id().with((label, role)),
                    if enabled {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                let clicked = enabled && (resp.clicked() || name.clicked());
                if clicked {
                    if let Some(p) = perm {
                        if on {
                            draft.remove(&p);
                        } else {
                            draft.insert(p);
                        }
                    }
                    resp.mark_changed();
                }
                let checked = allowed ^ clicked;
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Checkbox,
                        enabled,
                        checked,
                        format!("{role}: {label}"),
                    )
                });
                let box_rect = Rect::from_center_size(hit.center(), vec2(18., 18.));
                let edge = if enabled && (resp.hovered() || resp.has_focus()) {
                    pal.accent
                } else if checked {
                    pal.green_fg
                } else {
                    pal.muted
                };
                let p = ui.painter();
                p.rect(
                    box_rect,
                    5,
                    if checked { pal.green_bg } else { pal.card },
                    Stroke::new(1., edge),
                    StrokeKind::Inside,
                );
                if resp.has_focus() && enabled {
                    p.rect_stroke(
                        box_rect.expand(3.),
                        7,
                        Stroke::new(1.5, pal.accent),
                        StrokeKind::Outside,
                    );
                }
                if checked {
                    let c = hit.center();
                    p.line(
                        vec![c + vec2(-5., 0.), c + vec2(-1.5, 3.5), c + vec2(5., -4.)],
                        Stroke::new(2., pal.green_fg),
                    );
                }
                if enabled {
                    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                } else {
                    resp.on_hover_text(if checked { "Allowed" } else { "No access" });
                }
            }
            ui.painter().hline(row.x_range(), row.top(), stroke);
        }
        let table = Rect::from_min_max(head.min, pos2(head.right(), ui.cursor().top()));
        for at in [x, x + col] {
            ui.painter().vline(at, table.y_range(), stroke);
        }
        ui.painter()
            .rect_stroke(table, 8, stroke, StrokeKind::Inside);
    });
}

#[derive(Default)]
struct AccountEditor {
    original: Option<String>,
    domain: String,
    username: String,
    error: Option<&'static str>,
    removing: bool,
}

fn accounts(ui: &mut Ui, cx: &mut Ctx, editor: &mut Option<AccountEditor>) {
    let top = ui.cursor().top();
    card(ui, cx.pal, "Admin accounts", |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Add admin").clicked() {
                *editor = Some(AccountEditor::default());
            }
            ui.weak("These Windows accounts unlock admin mode when editing.");
        });
        let accounts = &cx.session.data().admin_accounts;
        if accounts.is_empty() {
            ui.weak("No accounts saved yet.");
        }
        for account in accounts {
            ui.separator();
            ui.push_id(account, |ui| {
                // Center the controls within one row, not the remaining scroll area.
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), ui.spacing().interact_size.y),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        if ui.button("Edit account").on_hover_text(account).clicked() {
                            let (domain, user) = account.split_once('\\').unwrap_or(("", account));
                            *editor = Some(AccountEditor {
                                original: Some(account.clone()),
                                domain: domain.into(),
                                username: user.into(),
                                ..Default::default()
                            });
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(account.as_str()).truncate())
                                .on_hover_text(account);
                        });
                    },
                );
            });
        }
    });
    super::super::guide::strip(ui,top,"Admin accounts","Add a Windows domain and username for automatic access. Choose Edit account to change or remove access.");
    let Some(form) = editor.as_mut() else { return };
    let modal = egui::Modal::new(egui::Id::new("admin_account_editor"))
        .show(ui.ctx(), |ui| account_form(ui, cx, form));
    if modal.inner || modal.should_close() {
        *editor = None;
    }
}

fn account_form(ui: &mut Ui, cx: &mut Ctx, form: &mut AccountEditor) -> bool {
    let mut close = false;
    ui.set_width(410f32.min(ui.ctx().content_rect().width() - 52.));
    if let Some(old) = form.original.as_deref().filter(|_| form.removing) {
        ui.heading("Remove automatic admin access?");
        ui.strong(old);
        ui.label("This removes automatic access on the next edit session. The current session stays unlocked.");
        ui.horizontal(|ui| {
            if ui.button("Cancel").clicked() {
                form.removing = false;
            }
            if ui
                .add(
                    Button::new(egui::RichText::new("Remove access").color(cx.pal.red_fg))
                        .fill(cx.pal.red_bg),
                )
                .clicked()
            {
                if cx.session.remove_admin_account(cx.now, old) {
                    cx.toasts.push(Toast::new("Automatic admin access removed"));
                    close = true;
                } else {
                    form.error = Some("This account is no longer available.");
                }
            }
        });
    } else {
        ui.heading(if form.original.is_some() {
            "Edit admin account"
        } else {
            "Add admin account"
        });
        ui.label("Use the Windows sign-in name. For a local account, enter the computer name as the domain.");
        for (label, value, hint) in [
            ("Domain", &mut form.domain, "LAB"),
            ("Username", &mut form.username, "jsmith"),
        ] {
            let name = ui.label(label);
            let field = ui.add(
                TextEdit::singleline(value)
                    .margin(crate::ui::widgets::FIELD_MARGIN)
                    .hint_text(hint)
                    .desired_width(f32::INFINITY),
            );
            let field = field.labelled_by(name.id);
            if field.changed() {
                form.error = None;
            }
        }
        let old = form.original.as_deref();
        if let Some(account) = old {
            ui.weak(format!(
                "Replacing {account}. Changes apply next time editing starts."
            ));
        }
        if !form.domain.trim().is_empty() && !form.username.trim().is_empty() {
            ui.strong(format!("{}\\{}", form.domain.trim(), form.username.trim()));
        }
        ui.horizontal_wrapped(|ui| {
            let save = if old.is_some() {
                "Save account"
            } else {
                "Grant admin access"
            };
            if ui
                .add(Button::new(egui::RichText::new(save).color(cx.pal.bg)).fill(cx.pal.text))
                .clicked()
            {
                match cx
                    .session
                    .save_admin_account(cx.now, old, &form.domain, &form.username)
                {
                    Ok(()) => {
                        cx.toasts.push(Toast::new("Admin account saved"));
                        close = true;
                    }
                    Err(message) => form.error = Some(message),
                }
            }
            if ui.button("Cancel").clicked() {
                close = true;
            }
            if old.is_some()
                && ui
                    .button(egui::RichText::new("Remove admin").color(cx.pal.red_fg))
                    .clicked()
            {
                form.removing = true;
                form.error = None;
            }
        });
    }
    if let Some(message) = form.error {
        ui.colored_label(cx.pal.red_fg, message);
    }
    close
}
