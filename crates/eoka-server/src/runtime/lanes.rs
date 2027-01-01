use std::collections::{HashMap, VecDeque};

use crate::session_lanes::tab_loads_at_once;

const FETCHES_AT_ONCE: usize = 32;
const READS_AT_ONCE: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Lane {
    Barrier,
    Page(String),
    PageFetch(String),
    PageRead(String),
    PageLook(String),
    PageWait(String),
    PageScript(String, u64),
    TabLoad(String),
    Independent,
}

impl Lane {
    pub(crate) fn on_page(command: &str, http_method: Option<&str>, page: String) -> Self {
        match command {
            "fetch" if only_reads(http_method) => Lane::PageFetch(page),
            "info" | "text" | "content" | "get_text" | "get_attribute" | "exists" | "frames" => {
                Lane::PageRead(page)
            }
            _ => Lane::Page(page),
        }
    }

    fn page(&self) -> Option<&str> {
        match self {
            Lane::Page(page)
            | Lane::PageFetch(page)
            | Lane::PageRead(page)
            | Lane::PageLook(page)
            | Lane::PageWait(page)
            | Lane::PageScript(page, _) => Some(page),
            Lane::Barrier | Lane::TabLoad(_) | Lane::Independent => None,
        }
    }

    fn free_of(&self, occupied: &HashMap<Lane, usize>) -> bool {
        if matches!(self, Lane::TabLoad(_)) {
            let loading: usize = occupied
                .iter()
                .filter(|(lane, _)| matches!(lane, Lane::TabLoad(_)))
                .map(|(_, loads)| loads)
                .sum();
            return !occupied.contains_key(self) && loading < tab_loads_at_once();
        }
        let Some(page) = self.page() else {
            return true;
        };
        let holders = |lane: fn(String) -> Lane| {
            occupied
                .get(&lane(page.to_owned()))
                .copied()
                .unwrap_or_default()
        };
        let (fetches, reads) = match self {
            Lane::PageFetch(_) => (FETCHES_AT_ONCE, usize::MAX),
            Lane::PageRead(_) => (usize::MAX, READS_AT_ONCE),
            _ => (1, 1),
        };
        self.joins_scripts(occupied)
            && holders(Lane::Page) == 0
            && (matches!(self, Lane::PageLook(_)) || holders(Lane::PageLook) == 0)
            && holders(Lane::PageFetch) < fetches
            && holders(Lane::PageRead) < reads
    }

    fn joins_scripts(&self, occupied: &HashMap<Lane, usize>) -> bool {
        occupied.keys().all(|held| {
            !matches!(held, Lane::PageScript(..)) || held == self || held.page() != self.page()
        })
    }

    fn until_left(&self) -> Self {
        match self {
            Lane::PageWait(page) | Lane::PageScript(page, _) => Lane::Page(page.clone()),
            lane => lane.clone(),
        }
    }

    fn once_left(&self) -> Self {
        match self {
            Lane::PageLook(page) => Lane::PageWait(page.clone()),
            lane => lane.clone(),
        }
    }

    fn waited_on(&self, occupied: &HashMap<Lane, usize>) -> bool {
        self.page()
            .is_some_and(|page| occupied.contains_key(&Lane::PageWait(page.to_owned())))
    }

    fn shares_its_page(&self) -> bool {
        matches!(self, Lane::PageFetch(_) | Lane::PageRead(_))
    }

    fn delays(&self, other: &Lane) -> bool {
        if *self == Lane::Barrier || *other == Lane::Barrier {
            return true;
        }
        if matches!(self, Lane::TabLoad(_)) {
            return self == other;
        }
        self.page().is_some()
            && self.page() == other.page()
            && (self == other || !self.shares_its_page() || !other.shares_its_page())
    }
}

pub(crate) fn only_reads(http_method: Option<&str>) -> bool {
    http_method.is_none_or(|method| {
        method.eq_ignore_ascii_case("GET") || method.eq_ignore_ascii_case("HEAD")
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Overtakes {
    Nothing,
    Waits,
    ItsPage,
}

struct Waiting<T> {
    ticket: u64,
    lane: Lane,
    operation: Option<String>,
    after: Option<u64>,
    overtakes: Overtakes,
    item: T,
}

struct Running {
    ticket: u64,
    lane: Lane,
    once_left: Lane,
    operation: Option<String>,
}

pub(crate) struct Lanes<T> {
    waiting: VecDeque<Waiting<T>>,
    running: Vec<Running>,
    next_ticket: u64,
    scripts_hold_every_page: bool,
}

impl<T> Default for Lanes<T> {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            running: Vec::new(),
            next_ticket: 0,
            scripts_hold_every_page: false,
        }
    }
}

impl<T> Lanes<T> {
    pub(crate) fn with_scripts_holding_every_page() -> Self {
        Self {
            scripts_hold_every_page: true,
            ..Self::default()
        }
    }

    fn follows_another_script(&self, index: usize) -> bool {
        let entry = &self.waiting[index];
        let running = self.running.iter().map(|entry| &entry.once_left);
        let ahead = self.waiting.iter().take(index).map(|entry| &entry.lane);
        self.scripts_hold_every_page
            && entry.overtakes != Overtakes::ItsPage
            && running
                .chain(ahead)
                .any(|lane| matches!(lane, Lane::PageScript(..)) && *lane != entry.lane)
    }

    pub(crate) fn admit(&mut self, lane: Lane, operation: Option<String>, item: T) {
        self.admit_past(Overtakes::Nothing, lane, operation, item);
    }

    pub(crate) fn admit_past(
        &mut self,
        overtakes: Overtakes,
        lane: Lane,
        operation: Option<String>,
        item: T,
    ) {
        self.enqueue(lane, operation, None, overtakes, item);
    }

    pub(crate) fn admit_beside_waits(&mut self, lane: Lane, operation: Option<String>, item: T) {
        self.admit_past(Overtakes::Waits, lane, operation, item);
    }

    pub(crate) fn admit_overtaking(&mut self, lane: Lane, operation: Option<String>, item: T) {
        self.admit_past(Overtakes::ItsPage, lane, operation, item);
    }

    pub(crate) fn admit_after_operation(&mut self, operation: Option<String>, item: T) {
        let after = operation
            .as_deref()
            .and_then(|operation| self.latest_for_operation(operation));
        self.enqueue(
            Lane::Independent,
            operation,
            after,
            Overtakes::Nothing,
            item,
        );
    }

    fn enqueue(
        &mut self,
        lane: Lane,
        operation: Option<String>,
        after: Option<u64>,
        overtakes: Overtakes,
        item: T,
    ) {
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        self.waiting.push_back(Waiting {
            ticket,
            lane,
            operation,
            after,
            overtakes,
            item,
        });
    }

    fn latest_for_operation(&self, operation: &str) -> Option<u64> {
        let waiting = self
            .waiting
            .iter()
            .filter(|entry| entry.operation.as_deref() == Some(operation))
            .map(|entry| entry.ticket);
        let running = self
            .running
            .iter()
            .filter(|entry| entry.operation.as_deref() == Some(operation))
            .map(|entry| entry.ticket);
        waiting.chain(running).max()
    }

    fn outstanding(&self, ticket: u64) -> bool {
        self.running.iter().any(|entry| entry.ticket == ticket)
            || self.waiting.iter().any(|entry| entry.ticket == ticket)
    }

    pub(crate) fn ready(&mut self) -> Vec<(u64, T)> {
        let mut started = Vec::new();
        if self.running.iter().any(|entry| entry.lane == Lane::Barrier) {
            return started;
        }
        let mut occupied: HashMap<Lane, usize> = HashMap::new();
        for entry in &self.running {
            *occupied.entry(entry.lane.clone()).or_default() += 1;
        }
        let mut index = 0;
        while index < self.waiting.len() {
            let entry = &self.waiting[index];
            let barrier = entry.lane == Lane::Barrier;
            let startable = if barrier {
                index == 0 && self.running.is_empty()
            } else {
                let unhindered = match entry.overtakes {
                    Overtakes::ItsPage => true,
                    Overtakes::Waits => entry.lane.free_of(&occupied),
                    Overtakes::Nothing => {
                        entry.lane.free_of(&occupied) && !entry.lane.waited_on(&occupied)
                    }
                };
                unhindered
                    && !self.follows_another_script(index)
                    && !entry.after.is_some_and(|ticket| self.outstanding(ticket))
            };
            if !startable {
                if barrier {
                    break;
                }
                *occupied.entry(entry.lane.until_left()).or_default() += 1;
                index += 1;
                continue;
            }
            let Some(entry) = self.waiting.remove(index) else {
                break;
            };
            let lane = entry.lane.until_left();
            *occupied.entry(lane.clone()).or_default() += 1;
            self.running.push(Running {
                ticket: entry.ticket,
                lane,
                once_left: entry.lane.once_left(),
                operation: entry.operation,
            });
            started.push((entry.ticket, entry.item));
            if barrier {
                break;
            }
        }
        started
    }

    pub(crate) fn leave(&mut self, ticket: u64) {
        if let Some(entry) = self.running.iter_mut().find(|entry| entry.ticket == ticket) {
            entry.lane = entry.once_left.clone();
        }
    }

    pub(crate) fn wanted(&self) -> impl Iterator<Item = u64> + '_ {
        self.running
            .iter()
            .filter(|running| {
                running.lane != running.once_left
                    && self
                        .waiting
                        .iter()
                        .find(|waiting| waiting.lane.page() == running.lane.page())
                        .is_some_and(|next| match running.once_left {
                            Lane::PageScript(..) => next.lane == running.once_left,
                            _ => next.overtakes == Overtakes::Waits,
                        })
            })
            .map(|running| running.ticket)
    }

    pub(crate) fn delays(&self, ticket: u64, lane: &Lane, overtakes: Overtakes) -> bool {
        self.running
            .iter()
            .find(|entry| entry.ticket == ticket)
            .is_some_and(|entry| {
                let holds_every_page =
                    self.scripts_hold_every_page && matches!(entry.once_left, Lane::PageScript(..));
                let passes = match overtakes {
                    Overtakes::Nothing => false,
                    Overtakes::Waits => matches!(entry.lane, Lane::PageWait(_)),
                    Overtakes::ItsPage => true,
                };
                (holds_every_page || entry.lane.delays(lane)) && !passes
            })
    }

    pub(crate) fn finish(&mut self, ticket: u64) {
        self.running.retain(|entry| entry.ticket != ticket);
    }

    pub(crate) fn withdraw(&mut self, matches: impl Fn(&T) -> bool) -> Option<T> {
        let index = self.waiting.iter().position(|entry| matches(&entry.item))?;
        self.waiting.remove(index).map(|entry| entry.item)
    }

    pub(crate) fn drain(&mut self) -> Vec<T> {
        self.waiting.drain(..).map(|entry| entry.item).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: &str) -> Lane {
        Lane::Page(id.to_owned())
    }

    fn names(started: Vec<(u64, &'static str)>) -> Vec<&'static str> {
        started.into_iter().map(|(_, name)| name).collect()
    }

    fn ticket(started: &[(u64, &'static str)], name: &str) -> u64 {
        started
            .iter()
            .find(|(_, item)| *item == name)
            .map(|(ticket, _)| *ticket)
            .unwrap()
    }

    #[test]
    fn pages_run_together_and_each_page_keeps_admission_order() {
        let mut lanes = Lanes::default();
        lanes.admit(page("a"), None, "a1");
        lanes.admit(page("b"), None, "b1");
        lanes.admit(page("a"), None, "a2");
        lanes.admit(page("a"), None, "a3");
        lanes.admit(page("b"), None, "b2");
        let first = lanes.ready();
        assert_eq!(names(first.clone()), ["a1", "b1"]);
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&first, "b1"));
        let second = lanes.ready();
        assert_eq!(names(second.clone()), ["b2"]);
        lanes.finish(ticket(&second, "b2"));
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&first, "a1"));
        let third = lanes.ready();
        assert_eq!(names(third.clone()), ["a2"]);
        lanes.finish(ticket(&third, "a2"));
        assert_eq!(names(lanes.ready()), ["a3"]);
    }

    fn fetch(id: &str) -> Lane {
        Lane::PageFetch(id.to_owned())
    }

    fn read(id: &str) -> Lane {
        Lane::PageRead(id.to_owned())
    }

    fn wait(id: &str) -> Lane {
        Lane::PageWait(id.to_owned())
    }

    #[test]
    fn only_get_and_head_fetches_and_plain_reads_share_their_page() {
        let lane = |command, method| Lane::on_page(command, method, "a".to_owned());
        for method in [None, Some("GET"), Some("head")] {
            assert_eq!(lane("fetch", method), fetch("a"), "{method:?}");
        }
        for method in ["POST", "put", "PATCH", "DELETE", "OPTIONS", "QUERY"] {
            assert_eq!(lane("fetch", Some(method)), page("a"), "{method}");
        }
        let sharing: Vec<&str> = eoka_protocol::all_operations()
            .iter()
            .map(|operation| operation.cmd)
            .filter(|command| lane(command, None) != page("a"))
            .collect();
        for command in &sharing {
            let operation = eoka_protocol::all_operations()
                .iter()
                .find(|operation| operation.cmd == *command);
            assert!(
                *command == "fetch" || operation.is_some_and(|operation| operation.read_only),
                "{command}"
            );
        }
        assert_eq!(sharing.len(), 8, "{sharing:?}");
    }

    #[test]
    fn shared_work_overlaps_only_itself_and_keeps_its_place_in_line() {
        let mut lanes = Lanes::default();
        lanes.admit(fetch("a"), None, "fetch 1");
        lanes.admit(read("a"), None, "read 1");
        lanes.admit(page("a"), None, "click");
        lanes.admit(fetch("a"), None, "fetch 2");
        lanes.admit(read("a"), None, "read 2");
        lanes.admit(fetch("b"), None, "other page");
        let first = lanes.ready();
        assert_eq!(names(first.clone()), ["fetch 1", "read 1", "other page"]);
        lanes.finish(ticket(&first, "read 1"));
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&first, "fetch 1"));
        let click = lanes.ready();
        assert_eq!(names(click.clone()), ["click"]);
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&click, "click"));
        assert_eq!(names(lanes.ready()), ["fetch 2", "read 2"]);
    }

    #[test]
    fn a_page_runs_a_bounded_number_of_fetches_and_reads_at_once() {
        for (lane, limit) in [(fetch("a"), FETCHES_AT_ONCE), (read("a"), READS_AT_ONCE)] {
            let mut lanes = Lanes::default();
            for _ in 0..limit * 2 {
                lanes.admit(lane.clone(), None, "shared");
            }
            lanes.admit(page("a"), None, "click");
            lanes.admit(lane.clone(), None, "after the click");
            let first = lanes.ready();
            assert_eq!(first.len(), limit);
            lanes.finish(first[0].0);
            lanes.finish(first[1].0);
            assert_eq!(names(lanes.ready()), ["shared", "shared"]);
        }
        let mut lanes = Lanes::default();
        for _ in 0..=READS_AT_ONCE {
            lanes.admit(read("a"), None, "read");
        }
        lanes.admit(fetch("a"), None, "fetch");
        let started = names(lanes.ready());
        assert_eq!(started.len(), READS_AT_ONCE + 1);
        assert_eq!(started.last(), Some(&"fetch"));
    }

    fn load(site: &str) -> Lane {
        Lane::TabLoad(site.to_owned())
    }

    #[test]
    fn tab_loads_of_one_site_keep_their_order_and_leave_other_sites_free() {
        let mut lanes = Lanes::default();
        lanes.admit(load("a.test"), None, "a1");
        lanes.admit(load("a.test"), None, "a2");
        lanes.admit(load("a.test"), None, "a3");
        let first = lanes.ready();
        assert_eq!(names(first.clone()), ["a1"]);
        lanes.finish(first[0].0);
        let second = lanes.ready();
        assert_eq!(names(second.clone()), ["a2"]);
        lanes.withdraw(|item| *item == "a3");
        lanes.admit(load("b.test"), None, "b1");
        assert_eq!(names(lanes.ready()), ["b1"]);
        assert!(load("a.test").delays(&load("a.test")));
        assert!(!load("a.test").delays(&load("b.test")));
    }

    #[test]
    fn tab_loads_overlap_up_to_a_limit_and_other_work_keeps_its_place_between_them() {
        let mut lanes = Lanes::default();
        let limit = tab_loads_at_once();
        for site in 0..=limit {
            lanes.admit(load(&format!("{site}.test")), None, "load");
        }
        lanes.admit(Lane::Barrier, None, "read the current tab");
        lanes.admit(load("later.test"), None, "later load");
        let first = lanes.ready();
        assert_eq!(first.len(), limit);
        lanes.finish(first[0].0);
        let last = lanes.ready();
        assert_eq!(names(last.clone()), ["load"]);
        for (ticket, _) in &first {
            lanes.finish(*ticket);
        }
        assert!(lanes.ready().is_empty());
        lanes.finish(last[0].0);
        let read = lanes.ready();
        assert_eq!(names(read.clone()), ["read the current tab"]);
        assert!(lanes.ready().is_empty());
        lanes.finish(read[0].0);
        assert_eq!(names(lanes.ready()), ["later load"]);
    }

    #[test]
    fn work_that_left_its_page_lets_the_page_move_on_but_not_a_barrier() {
        let mut lanes = Lanes::default();
        lanes.admit_beside_waits(wait("a"), None, "wait");
        let wait = lanes.ready();
        assert_eq!(names(wait.clone()), ["wait"]);
        assert_eq!(lanes.wanted().count(), 0);
        lanes.admit_beside_waits(page("a"), None, "click");
        lanes.admit(Lane::Barrier, None, "close the browser");
        assert!(lanes.ready().is_empty());
        assert!(lanes.wanted().eq([ticket(&wait, "wait")]));
        lanes.leave(ticket(&wait, "wait"));
        let click = lanes.ready();
        assert_eq!(names(click.clone()), ["click"]);
        assert_eq!(lanes.wanted().count(), 0);
        lanes.finish(ticket(&click, "click"));
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&wait, "wait"));
        assert_eq!(names(lanes.ready()), ["close the browser"]);
    }

    #[test]
    fn looks_start_together_in_line_and_hold_everything_else_until_they_leave() {
        let look = || Lane::PageLook("a".to_owned());
        let mut lanes = Lanes::default();
        lanes.admit(read("a"), None, "read");
        lanes.admit_beside_waits(look(), None, "wait 1");
        lanes.admit_beside_waits(look(), None, "wait 2");
        lanes.admit_beside_waits(page("a"), None, "click");
        lanes.admit_beside_waits(look(), None, "wait 3");
        lanes.admit(read("a"), None, "read after");
        let first = lanes.ready();
        assert_eq!(names(first.clone()), ["read"]);
        lanes.finish(ticket(&first, "read"));
        let waits = lanes.ready();
        assert_eq!(names(waits.clone()), ["wait 1", "wait 2"]);
        assert_eq!(lanes.wanted().count(), 2);
        lanes.leave(ticket(&waits, "wait 1"));
        assert!(lanes.ready().is_empty());
        lanes.leave(ticket(&waits, "wait 2"));
        let click = lanes.ready();
        assert_eq!(names(click.clone()), ["click"]);
        lanes.finish(ticket(&click, "click"));
        let last = lanes.ready();
        assert_eq!(names(last.clone()), ["wait 3"]);
        lanes.finish(ticket(&waits, "wait 1"));
        lanes.finish(ticket(&waits, "wait 2"));
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&last, "wait 3"));
        assert_eq!(names(lanes.ready()), ["read after"]);
    }

    #[test]
    fn calls_of_one_function_overlap_once_started_and_hold_back_everything_else() {
        let same = || Lane::PageScript("a".to_owned(), 1);
        for other in [
            page("a"),
            read("a"),
            fetch("a"),
            wait("a"),
            Lane::PageScript("a".to_owned(), 2),
        ] {
            let mut lanes = Lanes::default();
            lanes.admit(same(), None, "1");
            lanes.admit(same(), None, "2");
            lanes.admit_beside_waits(other, None, "other");
            lanes.admit(same(), None, "3");
            let first = lanes.ready();
            assert_eq!(names(first.clone()), ["1"]);
            assert!(lanes.ready().is_empty());
            assert!(lanes.wanted().eq([first[0].0]));
            lanes.leave(first[0].0);
            let second = lanes.ready();
            assert_eq!(names(second.clone()), ["2"]);
            assert_eq!(lanes.wanted().count(), 0);
            lanes.leave(second[0].0);
            lanes.finish(first[0].0);
            assert!(lanes.ready().is_empty());
            lanes.finish(second[0].0);
            let other = lanes.ready();
            assert_eq!(names(other.clone()), ["other"]);
            lanes.finish(other[0].0);
            assert_eq!(names(lanes.ready()), ["3"]);
        }
    }

    #[test]
    fn what_a_page_says_after_a_wait_still_waits_for_it() {
        for lane in [page("a"), read("a"), fetch("a")] {
            let mut lanes = Lanes::default();
            lanes.admit_beside_waits(wait("a"), None, "wait");
            let wait = lanes.ready();
            lanes.admit(lane, None, "ask");
            lanes.admit_beside_waits(page("a"), None, "click");
            lanes.admit(read("b"), None, "other page");
            assert_eq!(names(lanes.ready()), ["other page"]);
            assert_eq!(lanes.wanted().count(), 0);
            lanes.leave(ticket(&wait, "wait"));
            assert!(lanes.ready().is_empty());
            lanes.finish(ticket(&wait, "wait"));
            let ask = lanes.ready();
            assert_eq!(names(ask.clone()), ["ask"]);
            lanes.finish(ticket(&ask, "ask"));
            assert_eq!(names(lanes.ready()), ["click"]);
        }
    }

    #[test]
    fn a_stuck_page_never_delays_another_page_or_independent_work() {
        let mut lanes = Lanes::default();
        lanes.admit(page("stuck"), None, "never settles");
        assert_eq!(names(lanes.ready()), ["never settles"]);
        lanes.admit(page("stuck"), None, "queued behind");
        lanes.admit(page("other"), None, "read");
        lanes.admit(Lane::Independent, None, "new page");
        lanes.admit(Lane::Independent, None, "tabs");
        assert_eq!(names(lanes.ready()), ["read", "new page", "tabs"]);
        assert_eq!(lanes.drain(), ["queued behind"]);
    }

    #[test]
    fn overtaking_work_starts_past_a_stuck_page_and_later_work_waits_for_it() {
        let mut lanes = Lanes::default();
        lanes.admit(page("a"), None, "stuck behind a dialog");
        let stuck = lanes.ready();
        assert_eq!(names(stuck.clone()), ["stuck behind a dialog"]);
        lanes.admit(page("a"), None, "queued read");
        lanes.admit_overtaking(page("a"), None, "accept the dialog");
        lanes.admit(page("a"), None, "read after accepting");
        let accept = lanes.ready();
        assert_eq!(names(accept.clone()), ["accept the dialog"]);
        lanes.finish(ticket(&stuck, "stuck behind a dialog"));
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&accept, "accept the dialog"));
        let queued = lanes.ready();
        assert_eq!(names(queued.clone()), ["queued read"]);
        lanes.finish(ticket(&queued, "queued read"));
        assert_eq!(names(lanes.ready()), ["read after accepting"]);
    }

    #[test]
    fn overtaking_work_still_respects_a_barrier() {
        let mut lanes = Lanes::default();
        lanes.admit(page("a"), None, "stuck");
        let stuck = lanes.ready();
        lanes.admit(Lane::Barrier, None, "close the browser");
        lanes.admit_overtaking(page("a"), None, "accept the dialog");
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&stuck, "stuck"));
        let barrier = lanes.ready();
        assert_eq!(names(barrier.clone()), ["close the browser"]);
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&barrier, "close the browser"));
        assert_eq!(names(lanes.ready()), ["accept the dialog"]);
    }

    #[test]
    fn withdrawn_work_never_starts_and_frees_its_page() {
        let mut lanes = Lanes::default();
        lanes.admit(page("a"), None, "running wait");
        let running = lanes.ready();
        lanes.admit(page("a"), None, "queued wait");
        lanes.admit(page("a"), None, "title");
        assert_eq!(
            lanes.withdraw(|item| *item == "queued wait"),
            Some("queued wait")
        );
        assert_eq!(lanes.withdraw(|item| *item == "queued wait"), None);
        lanes.finish(ticket(&running, "running wait"));
        assert_eq!(names(lanes.ready()), ["title"]);
    }

    #[test]
    fn a_barrier_waits_for_earlier_work_and_holds_back_later_work() {
        let mut lanes = Lanes::default();
        lanes.admit(page("a"), None, "a1");
        lanes.admit(Lane::Independent, None, "free");
        lanes.admit(Lane::Barrier, None, "close");
        lanes.admit(page("b"), None, "b1");
        lanes.admit(Lane::Independent, None, "late");
        let first = lanes.ready();
        assert_eq!(names(first.clone()), ["a1", "free"]);
        lanes.finish(ticket(&first, "free"));
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&first, "a1"));
        let barrier = lanes.ready();
        assert_eq!(names(barrier.clone()), ["close"]);
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&barrier, "close"));
        assert_eq!(names(lanes.ready()), ["b1", "late"]);
    }

    #[test]
    fn a_barrier_does_not_overtake_work_queued_before_it() {
        let mut lanes = Lanes::default();
        lanes.admit(page("a"), None, "a1");
        lanes.admit(page("a"), None, "a2");
        lanes.admit(Lane::Barrier, None, "launch");
        let first = lanes.ready();
        assert_eq!(names(first.clone()), ["a1"]);
        lanes.finish(ticket(&first, "a1"));
        let second = lanes.ready();
        assert_eq!(names(second.clone()), ["a2"]);
        lanes.finish(ticket(&second, "a2"));
        assert_eq!(names(lanes.ready()), ["launch"]);
    }

    #[test]
    fn a_control_follows_only_the_admission_of_its_own_operation() {
        let mut lanes = Lanes::default();
        lanes.admit(page("a"), None, "blocked read");
        lanes.admit(page("a"), Some("op".into()), "admission");
        lanes.admit_after_operation(Some("op".into()), "get");
        lanes.admit_after_operation(Some("op".into()), "cancel");
        lanes.admit_after_operation(Some("unknown".into()), "unrelated get");
        lanes.admit_after_operation(None, "malformed get");
        let first = lanes.ready();
        assert_eq!(
            names(first.clone()),
            ["blocked read", "unrelated get", "malformed get"]
        );
        lanes.finish(ticket(&first, "blocked read"));
        let admission = lanes.ready();
        assert_eq!(names(admission.clone()), ["admission"]);
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&admission, "admission"));
        let get = lanes.ready();
        assert_eq!(names(get.clone()), ["get"]);
        lanes.finish(ticket(&get, "get"));
        assert_eq!(names(lanes.ready()), ["cancel"]);
    }

    #[test]
    fn a_control_for_a_running_admission_waits_for_it_to_finish() {
        let mut lanes = Lanes::default();
        lanes.admit(page("a"), Some("op".into()), "admission");
        let admission = lanes.ready();
        lanes.admit_after_operation(Some("op".into()), "get");
        assert!(lanes.ready().is_empty());
        lanes.finish(ticket(&admission, "admission"));
        assert_eq!(names(lanes.ready()), ["get"]);
        lanes.admit_after_operation(Some("op".into()), "late get");
        assert!(lanes.ready().is_empty());
    }
}
