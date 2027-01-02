//! What was asked for and is not done yet. One is opened after the other, so that all of them are on in the end, in the order in
//! which somebody turned them on.

use super::{
    Context, Duration, List, Offer, Package, Plugins, Ready, Refusal, Task, copy_of_package,
    hash_of, keep, read_in_background,
};

pub(super) enum Order {
    /// This one is on by the settings, and shows again what they say.
    Show(String),
    /// Somebody turned this one on, which was added before.
    TurnOn(String),
    /// Somebody said yes to this.
    Add(Box<Offer>),
    /// Somebody changed the package that they make.
    Try(Box<Offer>),
}

impl Order {
    pub(super) fn hash(&self) -> &str {
        match self {
            Self::Show(hash) | Self::TurnOn(hash) => hash,
            Self::Add(offer) | Self::Try(offer) => &offer.added.hash,
        }
    }

    fn only_shows(&self) -> bool {
        matches!(self, Self::Show(_))
    }
}

/// The one that is being done. Without this, nothing comes of it.
pub(super) struct Work {
    hash: String,
    only_shows: bool,
    _task: Task<()>,
}

impl Plugins {
    /// Does this after everything that was asked for before.
    pub(super) fn order(&mut self, order: Order, cx: &mut Context<Self>) {
        self.orders.push_back(order);
        self.next_order(cx);
        cx.notify();
    }

    pub(super) fn is_ordered(&self, hash: &str) -> bool {
        let is_at_work = self.work.as_ref().is_some_and(|work| work.hash == hash);
        is_at_work || self.orders.iter().any(|order| order.hash() == hash)
    }

    /// Nobody wants this one any more.
    pub(super) fn cancel(&mut self, hash: &str, cx: &mut Context<Self>) {
        self.orders.retain(|order| order.hash() != hash);
        self.work.take_if(|work| work.hash == hash);
        self.next_order(cx);
        cx.notify();
    }

    /// All are off. What somebody has just asked for still comes, for the time when they are on again.
    pub(super) fn cancel_shows(&mut self, cx: &mut Context<Self>) {
        self.orders.retain(|order| !order.only_shows());
        self.work.take_if(|work| work.only_shows);
        self.next_order(cx);
    }

    pub(super) fn next_order(&mut self, cx: &mut Context<Self>) {
        // A copy that is going may be the same file. And only the folder says which versions have to go for a new one.
        let has_looked = self.list != List::Unknown && self.leaving.is_empty();
        let adds = matches!(self.orders.front(), Some(Order::Add(_) | Order::Try(_)));
        if self.work.is_some() || (adds && !has_looked) {
            return;
        }
        let Some(order) = self.orders.pop_front() else {
            return;
        };
        let (hash, only_shows) = (order.hash().to_owned(), order.only_shows());
        let task = self.begin(order, cx);
        self.work = Some(Work {
            hash,
            only_shows,
            _task: task,
        });
    }

    fn begin(&self, order: Order, cx: &mut Context<Self>) -> Task<()> {
        match order {
            Order::Show(hash) => self.wait_for(self.open(hash, cx), Self::show_again, cx),
            Order::TurnOn(hash) => self.wait_for(self.open(hash, cx), Self::turn_on, cx),
            Order::Add(offer) if offer.added.reader().is_some() => self.add_reader(*offer, cx),
            Order::Add(offer) => self.wait_for(self.keep_offer(*offer, cx), Self::add, cx),
            Order::Try(offer) => self.wait_for(self.keep_offer(*offer, cx), Self::add_tried, cx),
        }
    }

    /// Reads what was offered once more, and writes our copy of it.
    fn keep_offer(&self, offer: Offer, cx: &Context<Self>) -> Task<Result<Ready, Refusal>> {
        let (file, folder) = (offer.file, self.folder.clone());
        let keep = move || {
            let ready = Ready::new(&file)?;
            let copy = copy_of_package(&folder, &ready.added.hash);
            keep(&file, &copy).map_err(|_| Refusal::NotSaved)?;
            Ok(ready)
        };
        read_in_background(keep, cx)
    }

    /// Reads our copy of a package.
    fn open(&self, hash: String, cx: &Context<Self>) -> Task<Result<Ready, Refusal>> {
        let copy = copy_of_package(&self.folder, &hash);
        let open = move || {
            let file = Package::read_file(&copy)?;
            // Somebody may have changed it, or the disk did.
            if hash_of(&file) == hash {
                Ready::new(&file)
            } else {
                Err(Refusal::Damaged)
            }
        };
        read_in_background(open, cx)
    }

    fn add_reader(&self, offer: Offer, cx: &mut Context<Self>) -> Task<()> {
        let Offer { file, added } = offer;
        let old = self.replaced_by(&added);
        let old = old.map(|one| one.hash.clone()).collect();
        let file = file.to_vec();
        let on = self
            .host
            .update(cx, |host, cx| host.turn_on_plugin(file, old, cx));
        let on = async move { on.await.map_err(Refusal::from) };
        let then = |this: &mut Self, _, cx: &mut Context<Self>| {
            this.take_in(added, cx);
            Ok(())
        };
        self.wait_for(on, then, cx)
    }

    fn wait_for<T: 'static>(
        &self,
        work: impl Future<Output = Result<T, Refusal>> + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) -> Result<(), Refusal> + 'static,
        cx: &Context<Self>,
    ) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let done = work.await;
            let _ = this.update(cx, |this, cx| {
                let done = done.and_then(|done| then(this, done, cx));
                // The next one that works does not take back what is wrong with this one.
                if let Err(refusal) = done {
                    this.refusal = Some(refusal);
                }
                // Not before that, or the next one could write a copy that is only about to go.
                this.work = None;
                this.next_order(cx);
                cx.notify();
            });
        })
    }

    /// Lets the scripts hear the last answers, when nobody has changed one for a while. One begins anew for that, and a key that is
    /// held down would start it all the time.
    pub(super) fn tell_answers_later(&mut self, rest: Duration, cx: &mut Context<Self>) {
        self.resting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(rest).await;
            let _ = this.update(cx, |this, cx| {
                this.resting = None;
                this.tell_answers(cx);
            });
        }));
    }

    fn tell_answers(&self, cx: &mut Context<Self>) {
        for added in self.added.iter().filter(|one| one.place().is_some()) {
            let settings = self.settings_of(added, cx);
            self.scripts.update(cx, |scripts, cx| {
                scripts.set_settings(&added.hash, settings, cx);
            });
        }
    }
}
