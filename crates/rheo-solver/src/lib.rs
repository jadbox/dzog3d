//! The engine's own motor solver.
//!
//! The instrument is a set of correspondences (the same corpuscle seen in two
//! views), not a point cloud. The pair relation is an essential motor solved by
//! the normalised eight-point algorithm; the capture is a groupoid whose
//! consecutive motors compose. COLMAP is only the oracle that scores this path.

pub mod chain;
pub mod linalg;
pub mod motor;
