mod dispatcher;
mod model;
mod proto;
mod resolver;

pub use model::{ProblemCell, ProblemId, ScoreboardModel, TeamId, TeamRow};
pub use proto::{decode_contest, encode_contest, load_contest, v1, v2026};
pub use resolver::{AutoController, Resolution, ResolverController, ResolverEvent};
