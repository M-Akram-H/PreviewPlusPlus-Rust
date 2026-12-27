//! "Sign Out", for whoever uses the app on another computer with a password.

use super::{App, Question};
use crate::{api, browser};
use leptos::task::spawn_local;

impl App {
    /// Saves everything first, which nobody can any more afterwards. Asks if that does not work.
    pub fn sign_out(self) {
        spawn_local(async move {
            self.session_saved().await;
            let Some(reason) = self.wait_until_saved().await else { return self.sign_out_now() };
            let question = Question::new("Sign out now?", "Sign Out Anyway", move || {
                self.give_up_all_words();
                self.sign_out_now();
            });
            self.ask(question.text(format!("{reason} Signing out now loses that.")));
        });
    }

    fn sign_out_now(self) {
        spawn_local(async move {
            match api::logout().await {
                // Nothing of the documents stays on the page. The address leads back to what is open.
                Ok(()) => browser::load_page_again(),
                Err(error) => self.report(error),
            }
        });
    }
}
