use std::future::Future;
use std::sync::Arc;

use eoka::Page;
use eoka_protocol::sidecar::ServerError;
use serde_json::Value;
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

    pub(crate) async fn wanted(&self) {
        match &self.0 {
            Some(seat) => seat.wanted.notified().await,
            None => std::future::pending().await,
        }
    }

    pub(crate) fn leave(&self) {
        if let Some(seat) = &self.0 {
            let _ = seat.leaving.send(seat.ticket);
        }
    }

    pub(crate) async fn leave_once_started<T>(
        &self,
        page: &Page,
        script: impl Future<Output = Result<T, ServerError>>,
    ) -> Result<T, ServerError> {
        let started = async {
            self.wanted().await;
            if page.eval::<Value>("0").no_await().await.is_ok() {
                self.leave();
            }
            std::future::pending().await
        };
        tokio::select! {
            biased;
            finished = script => finished,
            never = started => never,
        }
    }
}
