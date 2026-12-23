use super::card;
use crate::ui::app::{Ctx, Toast};
use egui::{Button, TextEdit};

#[derive(Default)]
pub(super) struct AdminTab {
    password: String,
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
            let field = ui.add(TextEdit::singleline(&mut st.password).password(true));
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
}
