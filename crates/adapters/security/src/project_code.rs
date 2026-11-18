use ceiba_projects::application::ports::{CodeGenerationError, ProjectCodeGenerator};
use ceiba_projects::domain::ProjectCode;

/// Generates project codes (E3-5) from the random source of the operating
/// system.
#[derive(Debug, Default, Clone, Copy)]
pub struct RandomProjectCodeGenerator;

impl ProjectCodeGenerator for RandomProjectCodeGenerator {
    fn generate(&self) -> Result<ProjectCode, CodeGenerationError> {
        let mut entropy = [0; ProjectCode::LENGTH];
        getrandom::fill(&mut entropy).map_err(|error| CodeGenerationError {
            message: format!("the random source of the system failed: {error}"),
        })?;
        Ok(ProjectCode::from_entropy(entropy))
    }
}
