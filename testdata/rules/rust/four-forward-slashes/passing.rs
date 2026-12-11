/// A real doc comment.
pub fn documented() {}

////////////////////
// A banner of slashes is not a four-slash doc comment.
////////////////////
pub const LIMIT: u8 = 3;

pub const TEXT: &str = "//// not a comment";
