#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FrameRef {
    pub id: String,
    pub url: String,
}

pub const MAX_FRAMES: usize = 64;
