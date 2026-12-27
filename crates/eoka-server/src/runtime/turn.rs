use std::future::Future;
use std::sync::Arc;

use tokio::sync::Notify;

#[derive(Clone, Default)]
pub struct Turn(Option<Arc<Seat>>);

struct Seat {
    wanted: Arc<Notify>,
    leave: Box<dyn Fn() + Send + Sync>,
}

impl Turn {
    pub(crate) fn new(wanted: Arc<Notify>, leave: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(Seat {
            wanted,
            leave: Box::new(leave),
        })))
    }

    pub(crate) fn leave(&self) {
        if let Some(seat) = &self.0 {
            (seat.leave)();
        }
    }

    async fn wanted(&self) {
        match &self.0 {
            Some(seat) => seat.wanted.notified().await,
            None => std::future::pending().await,
        }
    }

    pub(crate) async fn leave_once_wanted<T>(
        &self,
        work: impl Future<Output = T>,
        begun: impl Future<Output = bool>,
    ) -> T {
        let leaving = async {
            self.wanted().await;
            if begun.await {
                self.leave();
            }
            std::future::pending().await
        };
        tokio::select! {
            biased;
            finished = work => finished,
            never = leaving => never,
        }
    }
}
