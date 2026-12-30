//! Step definitions of transferring the ownership (E18-5, D102).

use ceiba_ui::gateway::{Failure, GatewayError, OrganizationRole};
use ceiba_ui::screens::ownership::{OwnershipDialog, OwnershipNotice};
use ceiba_ui::{Msg, Screen};
use cucumber::{given, then, when};

use crate::UiWorld;
use crate::support::{Call, refusal};

const ORGANIZATION: &str = "Taller Norte";

// On the server.

#[given(expr = "que {string} ofreció la propiedad a {string} en el servidor")]
fn offered(world: &mut UiWorld, owner: String, recipient: String) {
    world
        .server
        .offer(ORGANIZATION.to_owned(), owner, recipient);
}

/// From another window: the one before was cancelled.
#[when(expr = "{string} la cancela y se la ofrece a {string} en el servidor")]
fn offered_again(world: &mut UiWorld, owner: String, recipient: String) {
    offered(world, owner, recipient);
}

#[then(expr = "{string} tiene pendiente la oferta en el servidor")]
fn pending_on_server(world: &mut UiWorld, username: String) {
    let transfers = world.server.transfers.borrow();
    let transfer = transfers.get(ORGANIZATION).expect("no transfer");
    assert_eq!(transfer.recipient, username);
}

#[given(expr = "que falla la siguiente consulta de la transferencia")]
#[when(expr = "falla la siguiente consulta de la transferencia")]
fn next_load_fails(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::OwnershipTransfer, GatewayError::Unreachable);
}

#[when(expr = "{string} acepta la propiedad en el servidor")]
fn accepted_on_server(world: &mut UiWorld, username: String) {
    let transfer = world.server.transfers.borrow_mut().remove(ORGANIZATION);
    let transfer = transfer.expect("no transfer");
    assert_eq!(transfer.recipient, username);
    world
        .server
        .hand_over(&transfer.offered_by, &transfer.recipient);
}

#[when(expr = "la transferencia se cancela en el servidor")]
fn cancelled_on_server(world: &mut UiWorld) {
    world.server.transfers.borrow_mut().clear();
}

#[then(expr = "no hay ninguna transferencia en el servidor")]
fn none_on_server(world: &mut UiWorld) {
    assert!(world.server.transfers.borrow().is_empty());
}

#[then(expr = "{string} sigue siendo owner en el servidor")]
fn still_owner(world: &mut UiWorld, username: String) {
    world.server.with_account(&username, |account| {
        assert_eq!(account.role, OrganizationRole::Owner);
    });
}

#[given(expr = "que el servidor responde a la oferta de la propiedad con el error {string}")]
fn offer_refused(world: &mut UiWorld, code: String) {
    world.server.fail_next(Call::OfferOwnership, refusal(code));
}

#[given(expr = "que el servidor no responde a la oferta de la propiedad")]
fn offer_unanswered(world: &mut UiWorld) {
    world
        .server
        .fail_next(Call::OfferOwnership, GatewayError::Unreachable);
}

#[given(expr = "que la respuesta a la oferta de la propiedad se pierde")]
fn offer_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::OfferOwnership);
}

#[given(expr = "que la respuesta al aceptar la propiedad se pierde")]
fn acceptance_answer_lost(world: &mut UiWorld) {
    world.server.lost.borrow_mut().push(Call::AcceptOwnership);
}

// What the person does.

#[when(expr = "elige «Transferir la propiedad» en la fila de {string}")]
async fn chooses(world: &mut UiWorld, username: String) {
    assert!(world.app().offers_ownership(&username));
    world.send(Msg::TransferOwnershipPressed(username)).await;
}

#[when(expr = "confirma el modal de la propiedad")]
async fn confirms(world: &mut UiWorld) {
    assert!(world.app().ownership().dialog().is_some());
    world.send(Msg::DialogConfirmed).await;
}

#[when(expr = "cancela la transferencia")]
async fn cancels(world: &mut UiWorld) {
    world.send(Msg::CancelOwnershipPressed).await;
}

#[when(expr = "pulsa «Aceptar» en la transferencia")]
async fn accepts(world: &mut UiWorld) {
    world.send(Msg::AcceptOwnershipPressed).await;
}

#[when(expr = "pulsa «Rechazar» en la transferencia")]
async fn rejects(world: &mut UiWorld) {
    world.send(Msg::RejectOwnershipPressed).await;
}

#[when(expr = "pulsa «Reintentar» en la oferta")]
async fn retries(world: &mut UiWorld) {
    assert!(world.app().ownership().unseen_offer().is_some());
    world.send(Msg::RetryOwnershipPressed).await;
}

// What the person sees.

#[then(expr = "ve que ofreció la propiedad a {string}, sin poder cargarla")]
fn sees_unseen_offer(world: &mut UiWorld, recipient: String) {
    let unseen = world.app().ownership().unseen_offer().expect("no offer");
    assert_eq!(unseen.recipient(), Some(recipient.as_str()));
}

#[then(expr = "ve que ya hay una transferencia, sin poder cargarla")]
fn sees_unseen_transfer(world: &mut UiWorld) {
    let unseen = world.app().ownership().unseen_offer().expect("no offer");
    assert_eq!(unseen.recipient(), None);
}

#[then(expr = "la fila de {string} ofrece «Transferir la propiedad»")]
fn row_offers(world: &mut UiWorld, username: String) {
    assert!(world.app().offers_ownership(&username));
}

#[then(expr = "la fila de {string} no ofrece «Transferir la propiedad»")]
fn row_does_not_offer(world: &mut UiWorld, username: String) {
    assert!(matches!(world.app().screen(), Screen::Organization(_)));
    assert!(!world.app().offers_ownership(&username));
}

#[then(expr = "ve el modal para ofrecer la propiedad a {string}")]
fn offer_dialog(world: &mut UiWorld, username: String) {
    assert_eq!(
        world.app().ownership().dialog(),
        Some(&OwnershipDialog::Offer(username))
    );
}

#[then(expr = "ve el modal para aceptar la propiedad")]
fn acceptance_dialog(world: &mut UiWorld) {
    assert!(matches!(
        world.app().ownership().dialog(),
        Some(OwnershipDialog::Accept(_))
    ));
}

#[then(expr = "el modal de la propiedad se cierra")]
fn dialog_closed(world: &mut UiWorld) {
    assert_eq!(world.app().ownership().dialog(), None);
}

#[then(expr = "ve que ofreció la propiedad a {string}")]
fn sees_offered(world: &mut UiWorld, recipient: String) {
    let transfer = world.app().ownership().transfer().expect("no transfer");
    assert_eq!(transfer.recipient, recipient);
    assert!(world.app().ownership_to_answer().is_none());
}

#[then(expr = "ve que {string} le ofrece la propiedad")]
fn sees_offer(world: &mut UiWorld, owner: String) {
    let transfer = world.app().ownership_to_answer().expect("no transfer");
    assert_eq!(transfer.offered_by, owner);
}

#[then(expr = "no ve ninguna transferencia")]
fn sees_none(world: &mut UiWorld) {
    assert_eq!(world.app().ownership().transfer(), None);
}

#[then(expr = "no ve ninguna transferencia que responder")]
fn sees_none_to_answer(world: &mut UiWorld) {
    assert_eq!(world.app().ownership_to_answer(), None);
}

fn assert_notice(world: &UiWorld, notice: OwnershipNotice) {
    assert_eq!(world.app().ownership().notice(), Some(&notice));
}

#[then(expr = "ve el aviso de que la transferencia se canceló")]
fn notice_cancelled(world: &mut UiWorld) {
    assert_notice(world, OwnershipNotice::Cancelled);
}

#[then(expr = "ve el aviso de que rechazó la transferencia")]
fn notice_rejected(world: &mut UiWorld) {
    assert_notice(world, OwnershipNotice::Rejected);
}

#[then(expr = "ve el aviso de que ahora es owner")]
fn notice_accepted(world: &mut UiWorld) {
    assert_notice(world, OwnershipNotice::Accepted);
}

#[then(expr = "ve el aviso de que la transferencia ya no está pendiente")]
fn notice_not_pending(world: &mut UiWorld) {
    assert_notice(world, OwnershipNotice::NotPending);
}

#[then(expr = "ve el aviso de la propiedad de que su papel ya no se lo permite")]
fn notice_not_allowed(world: &mut UiWorld) {
    assert_notice(world, OwnershipNotice::NotAllowed);
}

#[then(expr = "ve el aviso de que no hubo respuesta sobre la propiedad")]
fn notice_unreachable(world: &mut UiWorld) {
    assert_notice(world, OwnershipNotice::Failed(Failure::Unreachable));
}

#[then(expr = "no ve ningún aviso de la propiedad")]
fn no_notice(world: &mut UiWorld) {
    assert_eq!(world.app().ownership().notice(), None);
}

#[then(expr = "ve el aviso {string} de la propiedad sobre {string}")]
fn notice_of_refusal(world: &mut UiWorld, code: String, username: String) {
    let notice = match code.as_str() {
        "ownership_transfer_pending" => OwnershipNotice::AlreadyPending,
        "account_deactivated" => OwnershipNotice::AccountDeactivated(username),
        "member_expelled" => OwnershipNotice::MemberExpelled(username),
        "account_not_found" => OwnershipNotice::AccountNotFound(username),
        "changed_meanwhile" => OwnershipNotice::ChangedMeanwhile,
        "not_allowed" => OwnershipNotice::NotAllowed,
        other => panic!("unknown refusal {other:?}"),
    };
    assert_notice(world, notice);
}

#[then(expr = "su papel en la sesión es owner")]
fn session_role_owner(world: &mut UiWorld) {
    let session = world.app().session().expect("no session");
    assert_eq!(session.organization.role, OrganizationRole::Owner);
}

#[then(expr = "se envía una sola petición para ofrecer la propiedad")]
fn one_offer(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::OfferOwnership), 1);
}

#[then(expr = "no se pide ninguna transferencia")]
fn none_asked(world: &mut UiWorld) {
    assert_eq!(world.server.count(Call::OwnershipTransfer), 0);
}
