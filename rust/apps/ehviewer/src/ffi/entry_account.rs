//! The surface of the account button of a list screen.

use std::sync::Arc;

use ehviewer_screens::account_button::AccountButton;

use super::access::Access;
use super::shell::Shell;

/// The inputs of the account button of one entry: the gallery lists and the
/// favorites have one. An entry without a button ignores them.
#[derive(uniffi::Object)]
pub struct EntryAccount {
    access: Access,
}

impl EntryAccount {
    fn write(&self, input: impl FnOnce(&mut AccountButton)) {
        self.access.write_model(|model| {
            if let Some(account) = model.account() {
                input(account);
            }
        });
    }
}

#[uniffi::export]
impl EntryAccount {
    /// The account button of entry `entry` of `shell`'s stack.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// The account button was tapped.
    pub fn tapped(&self) {
        self.write(AccountButton::tapped);
    }

    /// The sign-in question's button.
    pub fn sign_in_confirmed(&self) {
        self.write(AccountButton::sign_in_confirmed);
    }

    /// The reset button of the limits dialog.
    pub fn reset_limits(&self) {
        self.write(AccountButton::reset_tapped);
    }

    /// The account dialog was dismissed.
    pub fn dismiss_dialog(&self) {
        self.write(AccountButton::dismiss_dialog);
    }

    /// The message of the account button was shown.
    pub fn dismiss_notice(&self) {
        self.write(AccountButton::dismiss_notice);
    }
}
