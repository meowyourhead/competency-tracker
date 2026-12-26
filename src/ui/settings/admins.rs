use super::card;
use crate::model::{default_permissions, Permission, Permissions};
use crate::ui::app::{Ctx, Toast};
use egui::{Button, TextEdit};

#[derive(Default)]
pub(super) struct AdminTab {
    password: String,
    draft: Option<(Permissions, Permissions)>,
}

pub(super) fn show(ui: &mut egui::Ui, cx: &mut Ctx, st: &mut AdminTab) {
    card(ui, cx.pal, "Admin mode", |ui| {
        ui.label("Unlock shared settings, sections, imports and history rollback for this editing session.");
        if cx.session.is_admin() {
            if let Some(account) = cx.session.account() {
                ui.label(format!("Current Windows account: {account}"));
                let registered = cx.session.remembered_admin();
                let label = if registered {
                    ui.label("Admin mode starts automatically when you edit. Locking affects this session only.");
                    "Remove my automatic admin access"
                } else {
                    ui.label("Remember this account to unlock admin mode automatically each time you start editing this tracker.");
                    "Add current user as admin"
                };
                if ui.button(label).clicked()
                    && cx.session.remember_current_admin(cx.now, !registered)
                {
                    cx.toasts.push(Toast::new(if registered {
                        "Automatic access removed"
                    } else {
                        "Admin account saved"
                    }));
                }
            } else {
                ui.label(
                    "Windows account unavailable. Admin access lasts for this editing session.",
                );
            }
            ui.add_space(8.0);
            if ui.button("Lock admin mode").clicked() {
                cx.session.lock_admin();
            }
            return;
        }
        ui.add_enabled_ui(cx.session.is_editing(), |ui| {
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
    let admin = cx.session.is_admin();
    let saved = &cx.session.data().user_permissions;
    if !admin || st.draft.as_ref().is_none_or(|(base, _)| base != saved) {
        st.draft = Some((saved.clone(), saved.clone()));
    }
    let (base, draft) = st.draft.as_mut().unwrap();
    let save = card(ui, cx.pal, "Permissions", |ui| {
        if admin {
            ui.label("Choose what standard users can do in this tracker. Admins always have full access. Only admins can manage access.");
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
            ui.label("Only admins can change permissions.");
        }
        ui.add_space(6.);
        egui::Grid::new("permissions_matrix")
            .num_columns(3)
            .striped(true)
            .spacing([22., 6.])
            .min_row_height(26.)
            .show(ui, |ui| {
                ui.strong("Function");
                ui.strong("Standard user");
                ui.strong("Admin");
                ui.end_row();
                for &(p, label) in Permission::ALL {
                    let mut enabled = draft.contains(&p);
                    if !admin {
                        ui.label(label);
                        if enabled {
                            ui.colored_label(cx.pal.green_fg, "Allowed");
                        } else {
                            ui.weak("Denied");
                        }
                        ui.colored_label(cx.pal.green_fg, "Allowed");
                        ui.end_row();
                        continue;
                    }
                    let name = ui.add(egui::Label::new(label).sense(egui::Sense::click()));
                    let check = ui.checkbox(&mut enabled, "");
                    check.labelled_by(name.id);
                    if name.clicked() {
                        enabled = !enabled;
                    }
                    if enabled {
                        draft.insert(p);
                    } else {
                        draft.remove(&p);
                    }
                    ui.colored_label(cx.pal.green_fg, "Allowed");
                    ui.end_row();
                }
                ui.label("Manage admin access and permissions");
                ui.label("Denied");
                ui.colored_label(cx.pal.green_fg, "Allowed");
                ui.end_row();
            });
        if !admin {
            return false;
        }
        ui.add_space(8.);
        ui.horizontal(|ui| {
            let save = ui
                .add_enabled(draft != base, Button::new("Save permissions"))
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
