//! A package that somebody makes, as its folder is now. It goes through all that a file from somebody else does.

use std::path::Path;

use qaraoke_plugins::{Packed, hash_of};

use super::{Context, Offer, Order, Plugins, Ready, Refusal};
use crate::scripts;

/// A folder that fits.
pub struct Made {
    pub packed: Packed,
    /// With the answers that its questions start with.
    pub script: Option<scripts::Ready>,
    offer: Offer,
}

impl Made {
    pub fn read(folder: &Path) -> Result<Self, Refusal> {
        let packed = Packed::from_folder(folder)?;
        let Ready { added, script, .. } = Ready::of(&packed.package, hash_of(&packed.file))?;
        let questions = packed.package.about().questions.iter();
        let settings = questions.map(|one| (one.id.clone(), one.value(&one.start)));
        let settings = settings.collect();
        let script = script.map(|script| scripts::Ready { settings, ..script });
        let file = packed.file.clone().into();
        Ok(Self {
            packed,
            script,
            offer: Offer { file, added },
        })
    }
}

impl Plugins {
    /// Somebody makes a package. Only that one shows, and not what the settings have as on from the time before.
    pub fn begin_trying(&mut self) {
        self.tried = Some(String::new());
    }

    /// Turns it on without a question, because it is their own. It takes the place of the one that was tried before.
    pub fn try_made(&mut self, made: Made, cx: &mut Context<Self>) {
        self.refusal = None;
        self.order(Order::Try(Box::new(made.offer)), cx);
    }

    /// The answers that somebody gave to the questions of this one, or to those of the version before, and what that one remembers.
    pub fn answer_made(&self, made: &mut Made, cx: &gpui::App) {
        if let Some(script) = &mut made.script {
            script.settings = self.settings_of(&made.offer.added, cx);
            script.remembered = self.remembered(&made.offer.added, cx);
        }
    }

    /// After it was read once more and there is a copy of it. What was there before goes, whatever it was.
    pub(super) fn add_tried(
        &mut self,
        ready: Ready,
        cx: &mut Context<Self>,
    ) -> Result<(), Refusal> {
        // The only part that can still fail, so nothing has changed by then.
        self.add_font_of(&ready, cx)?;
        let hash = ready.added.hash.clone();
        let before = self.tried.replace(hash.clone()).unwrap_or_default();
        let has_script = ready.script.is_some();
        // Under its new hash nobody would find the package that it is from.
        self.keep_now(&before, cx);
        self.scripts.update(cx, |scripts, cx| {
            if has_script {
                scripts.rename(&before, &hash);
            } else {
                scripts.turn_off(&before, cx);
            }
        });
        if before.is_empty() {
            let old = self.added.iter().map(|one| one.hash.clone());
            let old: Vec<_> = old.filter(|old| *old != hash).collect();
            old.iter().for_each(|old| self.remove(old, cx));
        } else if before != hash {
            self.remove_tried(&before, &ready.added, cx);
        }
        self.add(ready, cx)
    }

    /// With another `id` it would be a plugin of its own, and stay. With the same one, [`Plugins::add`] takes it away and keeps
    /// the answers.
    fn remove_tried(&mut self, before: &str, added: &super::Added, cx: &mut Context<Self>) {
        let is_other = |one: &super::Added| one.hash == before && !added.is_version_of(one);
        if self.added.iter().any(is_other) {
            self.remove(before, cx);
        }
    }
}
