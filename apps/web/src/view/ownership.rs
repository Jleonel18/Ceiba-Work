//! Transferring the ownership (E18-5, D102): the pending transfer, its
//! notices and its dialogs, in «Organización» and in «Mis proyectos».

use ceiba_ui::Msg;
use ceiba_ui::gateway::OwnershipTransfer;
use ceiba_ui::screens::ownership::{OwnershipDialog, OwnershipNotice, UnseenOffer};
use leptos::ev;
use leptos::prelude::*;

use super::dialogs::{CloseButton, Modal};
use super::organization::ConfirmFoot;
use super::{FailureNotice, NoticeBox, TextNotice, store};
use crate::texts::{Around, OwnershipTexts};
use crate::time;

fn sending() -> bool {
    store().with(|app| app.ownership().is_sending())
}

fn texts() -> &'static OwnershipTexts {
    &store().texts().ownership
}

/// The pending transfer and what happened with it. The one the owner offered
/// shows only with `offered`: in «Mis proyectos» it only matters to whoever
/// has to answer it.
#[component]
pub fn OwnershipStatus(offered: bool) -> impl IntoView {
    let store = store();
    // Built again only when it changes, so its buttons keep the focus.
    let transfer = Memo::new(move |_| {
        store.with(|app| {
            let to_answer = app.ownership_to_answer().is_some();
            app.ownership()
                .transfer()
                .filter(|_| to_answer || offered)
                .map(|transfer| (transfer.clone(), to_answer))
        })
    });
    let unseen = Memo::new(move |_| {
        store.with(|app| app.ownership().unseen_offer().filter(|_| offered).cloned())
    });
    let notice = Memo::new(move |_| store.with(|app| app.ownership().notice().cloned()));
    view! {
        <div class="status ownership" role="status">
            {move || notice.get().map(|notice| view! { <Said notice=notice/> })}
            {move || unseen.get().map(|offer| view! { <Unseen offer=offer/> })}
            {move || transfer.get().map(|(transfer, to_answer)| if to_answer {
                view! { <Received transfer=transfer/> }.into_any()
            } else {
                view! { <Offered transfer=transfer/> }.into_any()
            })}
        </div>
        <Dialogs/>
    }
}

/// An offer the server has and this page could not read.
#[component]
fn Unseen(offer: UnseenOffer) -> impl IntoView {
    let store = store();
    let recipient = offer.recipient().map(str::to_owned);
    let title = move || match &recipient {
        Some(recipient) => {
            let (before, after) = texts().offered;
            format!("{before}{recipient}{after}")
        }
        None => texts().already_pending.title.to_owned(),
    };
    let loading = move || store.with(|app| app.ownership().is_loading());
    view! {
        <div class="notice">
            <i class="dot signal"></i>
            <span>
                <b>{title}</b>{move || texts().unseen_detail}
                <span class="notice-acts">
                    <button class="btn second small" type="button"
                        aria-disabled=move || loading().to_string()
                        on:click=move |_| store.send(Msg::RetryOwnershipPressed)>
                        {move || store.texts().retry}
                    </button>
                </span>
            </span>
        </div>
    }
}

/// What the owner sees until the other person answers.
#[component]
fn Offered(transfer: OwnershipTransfer) -> impl IntoView {
    let store = store();
    let OwnershipTransfer {
        recipient,
        expires_at,
        ..
    } = transfer;
    let title = move || {
        let (before, after) = texts().offered;
        format!("{before}{recipient}{after}")
    };
    let detail = move || {
        let (before, after) = texts().offered_detail;
        let when = time::local(&expires_at, store.with(|app| app.language()), true);
        format!("{before}{when}{after}")
    };
    view! {
        <div class="notice">
            <i class="dot ro"></i>
            <span>
                <b>{title}</b>{detail}
                <span class="notice-acts">
                    <button class="btn second small" type="button"
                        aria-label=move || texts().cancel_label
                        aria-disabled=move || sending().to_string()
                        on:click=move |_| store.send(Msg::CancelOwnershipPressed)>
                        {move || store.texts().cancel}
                    </button>
                </span>
            </span>
        </div>
    }
}

/// What the recipient has to answer.
#[component]
fn Received(transfer: OwnershipTransfer) -> impl IntoView {
    let store = store();
    let OwnershipTransfer {
        offered_by,
        expires_at,
        ..
    } = transfer;
    let title = {
        let offered_by = offered_by.clone();
        move || {
            let (before, between, after) = texts().received;
            let organization = store.organization_name();
            format!("{before}{offered_by}{between}{organization}{after}")
        }
    };
    let detail = move || {
        let (before, between, after) = texts().received_detail;
        let when = time::local(&expires_at, store.with(|app| app.language()), true);
        format!("{before}{offered_by}{between}{when}{after}")
    };
    view! {
        <div class="notice">
            <i class="dot ro"></i>
            <span>
                <b>{title}</b>{detail}
                <span class="notice-acts">
                    <button class="btn go small" type="button"
                        aria-disabled=move || sending().to_string()
                        on:click=move |_| store.send(Msg::AcceptOwnershipPressed)>
                        {move || texts().accept}
                    </button>
                    <button class="btn second small" type="button"
                        aria-disabled=move || sending().to_string()
                        on:click=move |_| store.send(Msg::RejectOwnershipPressed)>
                        {move || texts().reject}
                    </button>
                </span>
            </span>
        </div>
    }
}

/// What happened, or why it could not be done.
#[component]
fn Said(notice: OwnershipNotice) -> impl IntoView {
    let store = store();
    match notice {
        OwnershipNotice::Accepted => {
            let title = move || {
                let (before, after) = texts().accepted;
                format!("{before}{}{after}", store.organization_name())
            };
            let detail = move || texts().accepted_detail.to_owned();
            view! { <TextNotice title=title detail=detail dot="dot member"/> }.into_any()
        }
        OwnershipNotice::Rejected => {
            view! { <NoticeBox notice=move || texts().rejected dot="dot member"/> }.into_any()
        }
        OwnershipNotice::Cancelled => {
            view! { <NoticeBox notice=move || texts().cancelled dot="dot member"/> }.into_any()
        }
        OwnershipNotice::NotPending => {
            view! { <NoticeBox notice=move || texts().not_pending dot="dot signal"/> }.into_any()
        }
        OwnershipNotice::AlreadyPending => {
            view! { <NoticeBox notice=move || texts().already_pending dot="dot signal"/> }
                .into_any()
        }
        OwnershipNotice::ChangedMeanwhile => {
            view! { <NoticeBox notice=move || store.texts().changed_meanwhile dot="dot signal"/> }
                .into_any()
        }
        OwnershipNotice::NotAllowed => {
            view! { <NoticeBox notice=move || store.texts().not_allowed dot="dot signal"/> }
                .into_any()
        }
        OwnershipNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
        OwnershipNotice::AccountDeactivated(username) => about(username, move || {
            (
                store.texts().account_deactivated.0,
                texts().account_deactivated,
            )
        })
        .into_any(),
        OwnershipNotice::MemberExpelled(username) => about(username, move || {
            (store.texts().member_expelled.0, texts().member_expelled)
        })
        .into_any(),
        OwnershipNotice::AccountNotFound(username) => {
            about(username, move || store.texts().account_not_found).into_any()
        }
    }
}

/// A refusal about the person it was offered to: the title around their
/// name, and the detail.
fn about(
    username: String,
    words: impl Fn() -> (Around, &'static str) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let title = move || {
        let ((before, after), _) = words();
        format!("{before}{username}{after}")
    };
    let detail = move || words().1.to_owned();
    view! { <TextNotice title=title detail=detail dot="dot signal"/> }
}

#[component]
fn Dialogs() -> impl IntoView {
    let store = store();
    // Built again only when another one opens.
    let open = Memo::new(move |_| store.with(|app| app.ownership().dialog().cloned()));
    move || {
        open.get().map(|dialog| match dialog {
            OwnershipDialog::Offer(username) => {
                let title = {
                    let username = username.clone();
                    move || format!("{}{username}", texts().offer_title)
                };
                let lead = move || {
                    let (before, between, after) = texts().offer_lead;
                    let organization = store.organization_name();
                    format!("{before}{username}{between}{organization}{after}")
                };
                view! { <Confirm title=title lead=lead label=move || texts().transfer/> }.into_any()
            }
            OwnershipDialog::Accept(OwnershipTransfer { offered_by, .. }) => {
                let title =
                    move || format!("{}{}", texts().accept_title, store.organization_name());
                let lead = move || {
                    let (before, between, after) = texts().accept_lead;
                    let organization = store.organization_name();
                    format!("{before}{organization}{between}{offered_by}{after}")
                };
                view! { <Confirm title=title lead=lead label=move || texts().accept_button/> }
                    .into_any()
            }
        })
    }
}

/// Offering and accepting are confirmed, without the password.
#[component]
fn Confirm(
    title: impl Fn() -> String + Send + Sync + 'static,
    lead: impl Fn() -> String + Send + Sync + 'static,
    label: impl Fn() -> &'static str + Send + Sync + 'static,
) -> impl IntoView {
    let store = store();
    let confirm = move |ev: ev::SubmitEvent| {
        ev.prevent_default();
        store.send(Msg::DialogConfirmed);
    };
    view! {
        <Modal title_id="ownership-title" help_id="ownership-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div><h2 id="ownership-title">{title}</h2></div>
                    <CloseButton/>
                </div>
                <div class="dlg-body"><p class="lead" id="ownership-help">{lead}</p></div>
                <ConfirmFoot label=label sending=sending/>
            </form>
        </Modal>
    }
}
