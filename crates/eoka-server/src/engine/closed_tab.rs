use super::*;
use blockers::{Policy, Remedies, Whereabouts};
use eoka::Page;
use eoka_protocol::DetailCode;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Asker {
    Caller,
    Replay,
}

impl Engine {
    pub(super) fn leaves_closed_tabs(&self) -> bool {
        self.state
            .as_ref()
            .is_some_and(BrowserState::leaves_closed_tabs)
    }

    pub(super) fn leave_closed_tab(&mut self) {
        if let Some(state) = self.state.as_mut() {
            state.leave_closed_tab();
        }
    }

    pub fn tab_closed_itself(&self) -> bool {
        self.state.as_ref().is_some_and(BrowserState::closed_itself)
    }

    pub async fn notice_closed_tab(&mut self, request: &Request) {
        self.leave_closed_tab();
        if matches!(request, Request::AgentObserve(_)) {
            self.return_to_opener().await;
        }
    }

    async fn return_to_opener(&mut self) -> Option<String> {
        let opener = self.state.as_ref()?.opener_left_open()?;
        match self.select_destination(&opener).await {
            Ok(()) => Some(opener),
            Err(error) => {
                eprintln!("[eoka] could not return to the tab that opened the closed one: {error}");
                None
            }
        }
    }

    pub(super) async fn tell_closed_tab(
        &mut self,
        asker: Asker,
        command: &str,
        arguments: &Value,
        policy: Policy,
        before: Option<&Page>,
        answer: Answer,
    ) -> Answer {
        let concerns_the_tab = match &answer {
            Ok(reply) => reply.failure().map(|detail| detail.code),
            Err(error) => Some(error.detail().code),
        }
        .is_some_and(|code| {
            [DetailCode::TargetClosed, DetailCode::NoActiveTab]
                .iter()
                .any(|known| code == known.as_str())
        });
        if !concerns_the_tab {
            return answer;
        }
        self.leave_closed_tab();
        if self.tab_closed_itself() && self.chrome_is_quitting().await {
            self.forget_lost_browser().await;
            if let Some(loss) = self.loss_detail() {
                return match answer {
                    Err(error) if reconnect::names_no_tab(&error) => {
                        Err(reconnect::explain_lost_browser(error, loss))
                    }
                    answer => lost_mid_answer(answer, loss),
                };
            }
        }
        let whereabouts = if self.tab_closed_itself() {
            if asker == Asker::Replay {
                Whereabouts::Unknown
            } else {
                match self.return_to_opener().await {
                    Some(opener) => self.named_tab(&opener).await,
                    None => Whereabouts::NoTab,
                }
            }
        } else if let Some(opener) = self.opener_selected_after(before) {
            self.named_tab(&opener).await
        } else {
            return answer;
        };
        let session = self.session_name.clone();
        let remedies = Remedies::new(Some(&session));
        let name = self.guard().named(&remedies, command, arguments);
        blockers::explain_closing(answer, &remedies, &name, policy, &whereabouts)
    }

    fn opener_selected_after(&self, before: Option<&Page>) -> Option<String> {
        let opener = before
            .filter(|page| blockers::closed(page))
            .and_then(blockers::opener)?;
        let current = self.current_page()?;
        (current.target_id().as_str() == opener).then_some(opener)
    }

    async fn named_tab(&self, id: &str) -> Whereabouts {
        let listed = match self.state.as_ref() {
            Some(state) => state.list_tabs().await.unwrap_or_default(),
            None => Vec::new(),
        };
        listed
            .into_iter()
            .find(|tab| tab.id.as_str() == id)
            .map_or(Whereabouts::Unknown, |tab| Whereabouts::Opener {
                title: tab.title,
                url: tab.url,
            })
    }
}
