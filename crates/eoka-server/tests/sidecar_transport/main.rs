#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod blocked;
mod catalog;
mod framing;
mod lifecycle;
mod pages;
mod pointer;
mod script;
mod support;
