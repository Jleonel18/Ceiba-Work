use ceiba_identity::application::ports::{SecurityError, TeamCodeGenerator};
use ceiba_identity::domain::TeamCode;

/// Generates team codes from the random source of the operating system.
#[derive(Debug, Default, Clone, Copy)]
pub struct RandomTeamCodeGenerator;

impl TeamCodeGenerator for RandomTeamCodeGenerator {
    fn generate(&self) -> Result<TeamCode, SecurityError> {
        let mut entropy = [0; TeamCode::LENGTH];
        getrandom::fill(&mut entropy).map_err(|error| SecurityError {
            message: format!("the random source of the system failed: {error}"),
        })?;
        Ok(TeamCode::from_entropy(entropy))
    }
}
