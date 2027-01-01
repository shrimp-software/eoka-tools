use std::collections::VecDeque;
use std::time::{Duration, Instant};

const MAX_UNSEEN: usize = 8;
const QUEUEING: Duration = Duration::from_millis(50);

struct Unseen {
    number: u64,
    sent: Instant,
    filled: bool,
}

pub struct FrameWindow {
    unseen: VecDeque<Unseen>,
    limit: usize,
    quickest: Duration,
}

impl FrameWindow {
    pub fn new() -> Self {
        Self {
            unseen: VecDeque::new(),
            limit: 1,
            quickest: Duration::MAX,
        }
    }

    pub fn has_room(&self) -> bool {
        self.unseen.len() < self.limit
    }

    pub fn sending(&mut self, number: u64, now: Instant) {
        let filled = self.unseen.len() + 1 >= self.limit;
        self.unseen.push_back(Unseen {
            number,
            sent: now,
            filled,
        });
    }

    pub fn seen(&mut self, number: u64, now: Instant) {
        while let Some(frame) = self.unseen.pop_front_if(|frame| frame.number <= number) {
            let took = now.saturating_duration_since(frame.sent);
            self.quickest = self.quickest.min(took);
            if took > self.quickest + QUEUEING {
                self.limit = (self.limit - 1).max(1);
            } else if frame.filled {
                self.limit = (self.limit + 1).min(MAX_UNSEEN);
            }
        }
    }

    pub fn oldest_unseen(&self) -> Option<Instant> {
        self.unseen.front().map(|frame| frame.sent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn most_unseen(round_trip: Duration, transfer: Duration) -> usize {
        let mut window = FrameWindow::new();
        let mut now = Instant::now();
        let mut link_free = now;
        let mut arrivals = VecDeque::new();
        let mut most = 0;
        for number in 1..=200 {
            while !window.has_room() {
                let (seen, at) = arrivals.pop_front().unwrap();
                now = now.max(at);
                window.seen(seen, now);
            }
            window.sending(number, now);
            link_free = link_free.max(now) + transfer;
            arrivals.push_back((number, link_free + round_trip));
            if number > 100 {
                most = most.max(window.unseen.len());
            }
        }
        most
    }

    #[test]
    fn a_narrow_link_never_queues_more_than_one_extra_picture() {
        assert!(most_unseen(150 * MS, 700 * MS) <= 2);
        assert!(most_unseen(Duration::ZERO, 700 * MS) <= 2);
    }

    #[test]
    fn a_distant_viewer_on_a_wide_link_gets_pictures_ahead_of_its_answers() {
        assert_eq!(most_unseen(150 * MS, 5 * MS), MAX_UNSEEN);
    }

    #[test]
    fn seeing_a_picture_counts_for_every_one_before_it() {
        let mut window = FrameWindow::new();
        let now = Instant::now();
        window.limit = 3;
        for number in [4, 7, 9] {
            window.sending(number, now);
        }
        assert!(!window.has_room());
        window.seen(7, now + MS);
        assert_eq!(window.unseen.len(), 1);
        assert_eq!(window.oldest_unseen(), Some(now));
    }
}
