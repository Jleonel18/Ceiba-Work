//! How the contracts store the accounts a case needs, through the ports and
//! the only way an account is born: together with its first membership.

use ceiba_kernel::Id;

use crate::application::ports::{FoundingOutcome, OrganizationRepository, RegisterMemberOutcome};
use crate::domain::{Account, Organization, OrganizationId, OrganizationName, TeamCode};

/// The team code of the organization the seeded accounts belong to.
fn seed_team_code() -> TeamCode {
    TeamCode::parse("K7QM-2XRD-9TFA").unwrap()
}

/// Stores a new account with a membership. The first account of the storage
/// founds an organization; the next ones join it with its code. No event is
/// stored, so the cases that count events only see their own.
pub async fn store_account<O: OrganizationRepository>(organizations: &O, account: &Account) {
    let now = account.created_at();
    let existing = organizations
        .find_by_team_code(&seed_team_code())
        .await
        .unwrap();
    if let Some(organization) = existing {
        let (member, _) = organization
            .admit_with_code(&seed_team_code(), account.id(), Id::new_v7(now), now)
            .unwrap();
        let outcome = organizations
            .register_member(account, &member, &seed_team_code(), &[])
            .await
            .unwrap();
        assert_eq!(outcome, RegisterMemberOutcome::Saved);
    } else {
        let (organization, owner, _) = Organization::found(
            OrganizationId::new(Id::new_v7(now)),
            Id::new_v7(now),
            OrganizationName::new("Semilla").unwrap(),
            seed_team_code(),
            account.id(),
            now,
        );
        let outcome = organizations
            .save_founding(account, &organization, &owner, &[])
            .await
            .unwrap();
        assert_eq!(outcome, FoundingOutcome::Saved);
    }
}
