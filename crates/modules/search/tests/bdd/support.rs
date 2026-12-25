use ceiba_search::domain::{Query, QueryError};
use cucumber::World;

#[derive(Debug, Default, World)]
pub struct SearchWorld {
    /// What reading the last text gave.
    pub read: Option<Result<Query, QueryError>>,
}
