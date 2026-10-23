pub mod browser;
pub mod modals;
pub mod scanning;

use crate::app::{App, AppMode, ModalState};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &App) {
    match app.mode {
        AppMode::Scanning => {
            scanning::draw_scanning(frame, app);
        }
        AppMode::Browsing | AppMode::Quitting => {
            browser::draw_browser(frame, app);

            // Draw active modal overlay if any
            match &app.modal {
                ModalState::None => {}
                ModalState::Help => {
                    modals::draw_help_modal(frame, app);
                }
                ModalState::Info(_) => {
                    modals::draw_info_modal(frame, app);
                }
                ModalState::DeleteConfirm { .. } => {
                    modals::draw_delete_modal(frame, app);
                }
                ModalState::FilterPrompt => {
                    modals::draw_filter_modal(frame, app);
                }
            }
        }
    }
}
