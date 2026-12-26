use tokio::sync::mpsc;

#[derive(Default)]
pub struct Turn(Option<(u64, mpsc::UnboundedSender<u64>)>);

impl Turn {
    pub(super) fn new(ticket: u64, leaving: mpsc::UnboundedSender<u64>) -> Self {
        Self(Some((ticket, leaving)))
    }

    pub(crate) fn leave(&self) {
        if let Some((ticket, leaving)) = &self.0 {
            let _ = leaving.send(*ticket);
        }
    }
}
