use std::future::Future;
use std::sync::Arc;

use tokio::sync::{mpsc, Notify};

#[derive(Clone, Default)]
pub struct Turn(Option<Arc<Seat>>);

struct Seat {
    ticket: u64,
    wanted: Arc<Notify>,
    leaving: mpsc::UnboundedSender<u64>,
}

impl Turn {
    pub(super) fn new(
        ticket: u64,
        wanted: Arc<Notify>,
        leaving: mpsc::UnboundedSender<u64>,
    ) -> Self {
        Self(Some(Arc::new(Seat {
            ticket,
            wanted,
            leaving,
        })))
    }

    pub(crate) fn leave(&self) {
        if let Some(seat) = &self.0 {
            let _ = seat.leaving.send(seat.ticket);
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
