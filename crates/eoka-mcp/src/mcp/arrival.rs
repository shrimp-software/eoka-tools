use std::sync::{Arc, Mutex, PoisonError};

use eoka_server::session_lanes::{Admission, Place, SessionLanes};
use rmcp::model::{CallToolRequestParams, ClientRequest, Extensions, JsonRpcMessage};
use rmcp::service::{RxJsonRpcMessage, TxJsonRpcMessage};
use rmcp::transport::Transport;
use rmcp::RoleServer;
use serde_json::Value;

#[derive(Clone)]
struct Arrival(Arc<Mutex<Option<Arrived>>>);

pub(super) struct Arrived {
    pub(super) turn: Place,
    pub(super) landing: Option<Place>,
}

#[derive(Clone, Default)]
pub(super) struct Arrivals {
    turns: SessionLanes,
    landings: SessionLanes,
}

impl Arrivals {
    fn queue(&self, call: &CallToolRequestParams) -> Arrived {
        let tab_url = call
            .arguments
            .as_ref()
            .filter(|_| call.name == "new_tab")
            .and_then(|arguments| arguments.get("url"))
            .and_then(Value::as_str);
        let admission = tab_url.map_or_else(Admission::whole_session, Admission::loading_tab);
        Arrived {
            turn: self.turns.enter(admission, &call.name),
            landing: tab_url
                .is_some()
                .then(|| self.landings.enter(Admission::whole_session(), &call.name)),
        }
    }

    pub(super) fn of(&self, call: &CallToolRequestParams, extensions: &Extensions) -> Arrived {
        extensions
            .get::<Arrival>()
            .and_then(|arrival| {
                arrival
                    .0
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take()
            })
            .unwrap_or_else(|| self.queue(call))
    }
}

pub(super) struct InOrder<T> {
    pub(super) transport: T,
    pub(super) arrivals: Arrivals,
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
                let arrived = self.arrivals.queue(&call.params);
                call.extensions
                    .insert(Arrival(Arc::new(Mutex::new(Some(arrived)))));
            }
        }
        Some(message)
    }

    async fn close(&mut self) -> Result<(), Self::Error> {
        self.transport.close().await
    }
}
