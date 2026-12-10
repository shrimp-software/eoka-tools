use std::collections::HashMap;

pub type Labels = HashMap<(Option<String>, i64), String>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FrameRef {
    pub id: String,
    pub url: String,
}

pub const MAX_FRAMES: usize = 64;
