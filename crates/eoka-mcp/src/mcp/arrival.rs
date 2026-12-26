use std::sync::{Arc, Mutex, PoisonError};

use eoka_server::session_lanes::{Admission, Place, SessionLanes};
use rmcp::model::{ClientRequest, Extensions, JsonRpcMessage};
use rmcp::service::{RxJsonRpcMessage, TxJsonRpcMessage};
use rmcp::transport::Transport;
use rmcp::RoleServer;

#[derive(Clone)]
struct Arrival(Arc<Mutex<Option<Place>>>);

pub(super) struct InOrder<T> {
    pub(super) transport: T,
    pub(super) turns: SessionLanes,
}

impl<T: Transport<RoleServer>> Transport<RoleServer> for InOrder<T> {
    type Error = T::Error;

    fn send(
        &mut self,
        item: TxJsonRpcMessage<RoleServer>,
    ) -> impl std::future::Future<Output = Result<(), Self::Error>> + Send + 'static {
        self.transport.send(item)
    }

    async fn receive(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
        let mut message = self.transport.receive().await?;
        if let JsonRpcMessage::Request(request) = &mut message {
            if let ClientRequest::CallToolRequest(call) = &mut request.request {
                let place = queued(&self.turns, &call.params.name);
                call.extensions
                    .insert(Arrival(Arc::new(Mutex::new(Some(place)))));
            }
        }
        Some(message)
    }

    async fn close(&mut self) -> Result<(), Self::Error> {
        self.transport.close().await
    }
}

fn queued(turns: &SessionLanes, tool: &str) -> Place {
    turns.enter(Admission::whole_session(), tool)
}

pub(super) fn place(turns: &SessionLanes, tool: &str, extensions: &Extensions) -> Place {
    extensions
        .get::<Arrival>()
        .and_then(|arrival| {
            arrival
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take()
        })
        .unwrap_or_else(|| queued(turns, tool))
}
