//! Steps of the transfer of ownership (E18-5).

use ceiba_identity::application::ports::OrganizationRepository;
use ceiba_identity::application::{
    AnswerOwnershipTransfer, CancelOwnershipTransfer, OfferOwnership, OfferOwnershipError,
    OwnershipTransferError, OwnershipTransferSummary, ViewOwnershipTransfer,
    ViewOwnershipTransferError,
};
use ceiba_identity::domain::{IdentityEvent, OwnershipTransferId};
use ceiba_kernel::Id;
use cucumber::{given, then, when};

use crate::IdentityWorld;
use crate::steps::{
    InterruptedOrganizations, Meanwhile, account_named, instant, organization, organizations,
};

/// Why a step of a transfer was refused: the reasons of offering it and of
/// ending it in one type, so the same sentence serves both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Offer(OfferOwnershipError),
    Answer(OwnershipTransferError),
}

/// What the Owner or the recipient does with a transfer already offered.
#[derive(Debug, Clone, Copy)]
enum Ending {
    Accept,
    Reject,
    Cancel,
}

async fn offer_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    actor: &str,
    username: &str,
) -> Result<(), Refusal> {
    let actor = account_named(world, actor).await.id();
    OfferOwnership::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
    )
    .execute(actor, organization(world), username)
    .await
    .map_err(Refusal::Offer)
}

async fn offer(world: &IdentityWorld, actor: &str, username: &str) -> Result<(), Refusal> {
    offer_with(world, &organizations(world), actor, username).await
}

/// The transfer stored for the organization, or one that does not exist if
/// there is none.
async fn stored_transfer(world: &IdentityWorld) -> OwnershipTransferId {
    organizations(world)
        .find_ownership_transfer(organization(world))
        .await
        .unwrap()
        .map_or(OwnershipTransferId::new(Id::NIL), |transfer| transfer.id())
}

async fn end_with<O: OrganizationRepository>(
    world: &IdentityWorld,
    organizations: &O,
    actor: &str,
    transfer: OwnershipTransferId,
    ending: Ending,
) -> Result<(), Refusal> {
    let actor = account_named(world, actor).await.id();
    let organization = organization(world);
    let answer = AnswerOwnershipTransfer::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
    );
    let cancel = CancelOwnershipTransfer::new(
        &world.accounts,
        organizations,
        &world.events,
        &world.clock,
        &world.ids,
    );
    match ending {
        Ending::Accept => answer.accept(actor, organization, transfer).await,
        Ending::Reject => answer.reject(actor, organization, transfer).await,
        Ending::Cancel => cancel.execute(actor, organization, transfer).await,
    }
    .map_err(Refusal::Answer)
}

async fn end(world: &IdentityWorld, actor: &str, ending: Ending) -> Result<(), Refusal> {
    let transfer = stored_transfer(world).await;
    end_with(world, &organizations(world), actor, transfer, ending).await
}

/// `actor` accepts the pending transfer offered to them.
pub(crate) async fn accept_ownership(world: &IdentityWorld, actor: &str) {
    end(world, actor, Ending::Accept).await.unwrap();
}

/// Whether `actor` could accept it, for the steps that do something else at
/// the same time.
pub(crate) async fn try_to_accept_ownership(world: &IdentityWorld, actor: &str) -> bool {
    end(world, actor, Ending::Accept).await.is_ok()
}

async fn view(
    world: &IdentityWorld,
    actor: &str,
) -> Result<Option<OwnershipTransferSummary>, ViewOwnershipTransferError> {
    let actor = account_named(world, actor).await.id();
    ViewOwnershipTransfer::new(&world.accounts, &organizations(world), &world.clock)
        .execute(actor, organization(world))
        .await
}

// --- Offering ---

#[given(expr = "que {string} ofreció la propiedad a {string}")]
#[when(expr = "{string} ofrece la propiedad a {string}")]
async fn offers(world: &mut IdentityWorld, actor: String, username: String) {
    offer(world, &actor, &username).await.unwrap();
}

#[when(expr = "{string} intenta ofrecer la propiedad a {string}")]
async fn tries_to_offer(world: &mut IdentityWorld, actor: String, username: String) {
    world.transfer = Some(offer(world, &actor, &username).await);
}

#[when(expr = "{string} ofrece la propiedad a {string} y a {string} a la vez")]
async fn offers_twice_at_once(
    world: &mut IdentityWorld,
    actor: String,
    first: String,
    second: String,
) {
    // Both find no pending transfer before either saves.
    let (first, second) =
        futures::join!(offer(world, &actor, &first), offer(world, &actor, &second));
    world.simultaneous_transfers = vec![first, second];
}

#[when(
    expr = "{string} expulsa a {string} justo después de que {string} lea a {string} para ofrecerle la propiedad"
)]
async fn expelled_while_being_offered(
    world: &mut IdentityWorld,
    expelled_by: String,
    expelled: String,
    actor: String,
    recipient: String,
) {
    assert_eq!(expelled, recipient, "the scenario expels the recipient");
    let result = {
        let world = &*world;
        let meanwhile = Meanwhile::ExpelledBy(expelled_by);
        let organizations = InterruptedOrganizations::new(world, &recipient, meanwhile).await;
        offer_with(world, &organizations, &actor, &recipient).await
    };
    world.transfer = Some(result);
}

// --- Answering and cancelling ---

#[when(expr = "{string} acepta la propiedad")]
async fn accepts(world: &mut IdentityWorld, actor: String) {
    end(world, &actor, Ending::Accept).await.unwrap();
}

#[when(expr = "{string} rechaza la propiedad")]
async fn rejects(world: &mut IdentityWorld, actor: String) {
    end(world, &actor, Ending::Reject).await.unwrap();
}

#[when(expr = "{string} cancela la transferencia")]
async fn cancels(world: &mut IdentityWorld, actor: String) {
    end(world, &actor, Ending::Cancel).await.unwrap();
}

#[when(expr = "{string} intenta aceptar la propiedad")]
async fn tries_to_accept(world: &mut IdentityWorld, actor: String) {
    world.transfer = Some(end(world, &actor, Ending::Accept).await);
}

#[when(expr = "{string} intenta rechazar la propiedad")]
async fn tries_to_reject(world: &mut IdentityWorld, actor: String) {
    world.transfer = Some(end(world, &actor, Ending::Reject).await);
}

#[when(expr = "{string} intenta cancelar la transferencia")]
async fn tries_to_cancel(world: &mut IdentityWorld, actor: String) {
    world.transfer = Some(end(world, &actor, Ending::Cancel).await);
}

#[given("que esa transferencia sigue a la vista en otra ventana")]
async fn still_shown_elsewhere(world: &mut IdentityWorld) {
    world.seen_transfer = Some(stored_transfer(world).await);
}

async fn end_the_seen_one(world: &mut IdentityWorld, actor: &str, ending: Ending) {
    let seen = world
        .seen_transfer
        .expect("a window still shows a transfer");
    let result = end_with(world, &organizations(world), actor, seen, ending).await;
    world.transfer = Some(result);
}

#[when(expr = "{string} intenta aceptar la propiedad desde esa ventana")]
async fn tries_to_accept_the_seen_one(world: &mut IdentityWorld, actor: String) {
    end_the_seen_one(world, &actor, Ending::Accept).await;
}

#[when(expr = "{string} intenta rechazar la propiedad desde esa ventana")]
async fn tries_to_reject_the_seen_one(world: &mut IdentityWorld, actor: String) {
    end_the_seen_one(world, &actor, Ending::Reject).await;
}

#[when(expr = "{string} intenta cancelar la transferencia desde esa ventana")]
async fn tries_to_cancel_the_seen_one(world: &mut IdentityWorld, actor: String) {
    end_the_seen_one(world, &actor, Ending::Cancel).await;
}

#[when(expr = "{string} acepta la propiedad y {string} la cancela a la vez")]
async fn accepts_and_cancels_at_once(world: &mut IdentityWorld, recipient: String, owner: String) {
    // Both find the transfer pending before either saves.
    let (accepted, cancelled) = futures::join!(
        end(world, &recipient, Ending::Accept),
        end(world, &owner, Ending::Cancel),
    );
    world.simultaneous_transfers = vec![accepted, cancelled];
}

#[when(
    expr = "{string} expulsa a {string} justo después de que {string} empiece a aceptar la propiedad"
)]
async fn expelled_while_accepting(
    world: &mut IdentityWorld,
    expelled_by: String,
    expelled: String,
    actor: String,
) {
    assert_eq!(expelled, actor, "the scenario expels the one who accepts");
    let result = {
        let world = &*world;
        let meanwhile = Meanwhile::ExpelledBy(expelled_by);
        let organizations = InterruptedOrganizations::new(world, &actor, meanwhile).await;
        let transfer = stored_transfer(world).await;
        end_with(world, &organizations, &actor, transfer, Ending::Accept).await
    };
    world.transfer = Some(result);
}

// --- What is seen ---

#[then(expr = "{string} ve una transferencia de {string} a {string} que vence el {string}")]
async fn sees_transfer(
    world: &mut IdentityWorld,
    actor: String,
    offered_by: String,
    recipient: String,
    expires_at: String,
) {
    let expected = OwnershipTransferSummary {
        id: stored_transfer(world).await,
        offered_by,
        recipient,
        expires_at: instant(&expires_at),
    };
    assert_eq!(view(world, &actor).await, Ok(Some(expected)));
}

#[then(expr = "{string} no ve ninguna transferencia")]
async fn sees_no_transfer(world: &mut IdentityWorld, actor: String) {
    assert_eq!(view(world, &actor).await, Ok(None));
}

#[then(expr = "{string} no puede consultar la transferencia")]
async fn may_not_ask(world: &mut IdentityWorld, actor: String) {
    assert_eq!(
        view(world, &actor).await,
        Err(ViewOwnershipTransferError::NotAllowed)
    );
}

#[then(expr = "la propiedad pasó de {string} a {string}")]
async fn ownership_went_from_to(world: &mut IdentityWorld, from: String, to: String) {
    let from = account_named(world, &from).await.id();
    let to = account_named(world, &to).await.id();
    let transferred = world.events.published().iter().any(|event| {
        matches!(
            event,
            IdentityEvent::OwnershipTransferred { account_id, previous_owner, .. }
                if *account_id == to && *previous_owner == from
        )
    });
    assert!(transferred, "{:?}", world.events.published());
}

// --- Refusals ---

#[then(expr = "la transferencia se rechaza porque {}")]
async fn transfer_is_refused(world: &mut IdentityWorld, reason: String) {
    let Some(Err(refusal)) = &world.transfer else {
        panic!("expected a refusal, got {:?}", world.transfer);
    };
    let offer = |error| Some(Refusal::Offer(error));
    let answer = |error| Some(Refusal::Answer(error));
    let expected = match reason.as_str() {
        "no tiene permiso" => [
            offer(OfferOwnershipError::NotAllowed),
            answer(OwnershipTransferError::NotAllowed),
        ],
        "algo cambió mientras tanto" => [
            offer(OfferOwnershipError::Changed),
            answer(OwnershipTransferError::Changed),
        ],
        "no hay ninguna pendiente" => [answer(OwnershipTransferError::NoTransfer), None],
        "ya hay una pendiente" => [offer(OfferOwnershipError::AlreadyPending), None],
        "ya es el owner" => [offer(OfferOwnershipError::AlreadyOwner), None],
        "la cuenta no existe" => [offer(OfferOwnershipError::AccountNotFound), None],
        "está expulsado" => [offer(OfferOwnershipError::MemberExpelled), None],
        "la cuenta está desactivada" => [offer(OfferOwnershipError::AccountDeactivated), None],
        other => panic!("unknown rejection reason {other:?}"),
    };
    assert!(
        expected
            .iter()
            .flatten()
            .any(|expected| expected == refusal),
        "refused with {refusal:?}, not because {reason:?}"
    );
}

#[then("solo una de las dos respuestas a la transferencia se acepta")]
async fn only_one_is_accepted(world: &mut IdentityWorld) {
    let results = &world.simultaneous_transfers;
    let accepted = results.iter().filter(|result| result.is_ok()).count();
    assert_eq!(accepted, 1, "results: {results:?}");
}

#[then("la otra se rechaza porque algo cambió mientras tanto")]
async fn the_other_is_stale(world: &mut IdentityWorld) {
    let refused: Vec<_> = world
        .simultaneous_transfers
        .iter()
        .filter_map(|result| result.as_ref().err())
        .collect();
    assert!(
        matches!(
            refused[..],
            [Refusal::Offer(OfferOwnershipError::Changed)
                | Refusal::Answer(OwnershipTransferError::Changed)]
        ),
        "{refused:?}"
    );
}
