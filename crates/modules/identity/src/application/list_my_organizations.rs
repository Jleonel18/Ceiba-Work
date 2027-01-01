use super::ports::{OrganizationRepository, StorageError};
use crate::domain::{AccountId, OrganizationId, OrganizationRole};

/// What a person sees of one organization they belong to. Never its team
/// code: only an Owner or an Admin sees it, with `ViewTeamCode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationSummary {
    pub id: OrganizationId,
    pub name: String,
    pub role: OrganizationRole,
    /// Expelled from it (E1-7): listed anyway, so the person knows why they
    /// cannot enter.
    pub expelled: bool,
}

/// Use case: a person learns which organizations they belong to and with
/// which role, so the client takes them to theirs (E13-3). Switching between
/// organizations is E18-3, outside this use case.
///
/// No role is checked: an account only ever asks for its own memberships,
/// as with `ListSessions`.
pub struct ListMyOrganizations<'a, O> {
    organizations: &'a O,
}

impl<'a, O> ListMyOrganizations<'a, O>
where
    O: OrganizationRepository,
{
    pub fn new(organizations: &'a O) -> Self {
        Self { organizations }
    }

    /// `actor` is the account that asks. Every membership is listed, expelled
    /// ones too but not the ones left on one's own (E18-9), ordered by name and then by identifier, so two
    /// organizations with the same name always come in the same order.
    pub async fn execute(
        &self,
        actor: AccountId,
    ) -> Result<Vec<OrganizationSummary>, StorageError> {
        let memberships = self.organizations.memberships_of(actor).await?;
        let mut summaries = Vec::with_capacity(memberships.len());
        for member in memberships.into_iter().filter(|m| !m.has_left()) {
            let organization = self
                .organizations
                .find_by_id(member.organization_id())
                .await?;
            // A membership always has its organization in the same storage,
            // and organizations are never deleted; one missing has nothing
            // to show.
            let Some(organization) = organization else {
                continue;
            };
            summaries.push(OrganizationSummary {
                id: organization.id(),
                name: organization.name().as_str().to_owned(),
                role: member.role(),
                expelled: member.is_expelled(),
            });
        }
        summaries
            .sort_by(|a, b| (a.name.as_str(), a.id.as_id()).cmp(&(b.name.as_str(), b.id.as_id())));
        Ok(summaries)
    }
}
