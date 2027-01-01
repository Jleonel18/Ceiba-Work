//! The tab «Organización» (E1-5 to E1-8), as approved in
//! `docs/mockups/organizacion.html` (D36).

use ceiba_ui::gateway::{OrganizationMember, OrganizationRole};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::create::NameError;
use ceiba_ui::screens::organization::{
    CopyTarget, LeaveDialog, LeaveNotice, MemberFilter, OrganizationDialog, OrganizationNotice,
    RenameForm, RenameNotice, ResetCodeNotice, RoleRefusal,
};
use ceiba_ui::{Msg, Screen};
use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::administration::{AdministerDialog, OrganizationProjects};
use super::dialogs::{CloseButton, Modal};
use super::ownership::OwnershipStatus;
use super::{
    FailureNotice, NoticeBox, Spinner, TextNotice, TopBar, focus, focus_first_item, menu_keys,
    store,
};
use crate::time;

/// Copy and regenerate, under a code to share (E1-8, E3-5).
#[component]
pub fn CodeBox(
    title: impl Fn() -> &'static str + Send + Sync + 'static,
    code: impl Fn() -> Option<String> + Send + Sync + 'static,
    help: impl Fn() -> String + Send + Sync + 'static,
    copied: impl Fn() -> bool + Send + Sync + 'static,
    /// It could not be loaded: say so, and offer to ask for it again.
    failed: impl Fn() -> bool + Send + Sync + Copy + 'static,
    target: CopyTarget,
    regenerate: Msg,
) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    view! {
        <div class="block">
            <h2 class="label" id="code-title">{title}</h2>
            <div class="codebox" aria-labelledby="code-title">
                <span class="code-value">{move || code().unwrap_or_else(|| "····-····-····".to_owned())}</span>
                <p>{help}</p>
                {move || failed().then(|| view! {
                    <p class="err"><i class="dot sm signal"></i>{t().code_failed}</p>
                    <div class="row">
                        <button class="btn second small" type="button" on:click=move |_| store.send(Msg::ReloadCodePressed)>
                            {t().retry}
                        </button>
                    </div>
                })}
                <div class="row" class:hidden-row=failed>
                    <button class="btn second small" type="button" on:click=move |_| store.send(Msg::CopyPressed(target))>
                        <svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><rect x="4.5" y="4.5" width="8" height="8" rx="1.5"/><path d="M9.5 4.5V2.5a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2"/></svg>
                        {move || t().copy}
                    </button>
                    <button class="btn second small" type="button" on:click=move |_| store.send(regenerate.clone())>
                        <svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M12 7a5 5 0 1 1-1.5-3.5M12 1.5v3h-3"/></svg>
                        {move || t().regenerate}
                    </button>
                </div>
                <span class="copied" role="status">
                    {move || copied().then(|| view! { <i class="dot sm member"></i>{t().copied} })}
                </span>
            </div>
        </div>
    }
}

/// The footer of a confirmation: «Cancelar» and the main action.
#[component]
pub fn ConfirmFoot(
    label: impl Fn() -> &'static str + Send + Sync + 'static,
    sending: impl Fn() -> bool + Send + Sync + Copy + 'static,
) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    view! {
        <div class="dlg-foot">
            <button class="btn second" type="button" on:click=move |_| store.send(Msg::DialogClosed)>{move || t().cancel}</button>
            <button class="btn go" type="submit" aria-disabled=move || sending().to_string()>
                {move || if sending() { view! { <Spinner/> }.into_any() } else { ().into_any() }}
                {label}
            </button>
        </div>
    }
}

#[component]
pub fn OrganizationScreen() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let manages = move || store.organization(|page| page.manages());
    let name = move || store.organization_name();
    // Drawn once: the focus comes back to it when its window closes.
    let renames = Memo::new(move |_| manages());
    // The row whose menu is open, and where to draw it.
    let menu = RwSignal::new(None::<(String, f64, f64)>);
    let escape = window_event_listener(ev::keydown, move |ev: ev::KeyboardEvent| {
        if ev.key() == "Escape" && menu.with_untracked(Option::is_some) {
            // Back to the button that opened it.
            let opener = document()
                .query_selector(OPENER)
                .ok()
                .flatten()
                .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok());
            menu.set(None);
            if let Some(opener) = opener {
                let _ = opener.focus();
            }
        }
    });
    let outside = window_event_listener(ev::click, move |_| menu.set(None));
    on_cleanup(move || {
        escape.remove();
        outside.remove();
    });
    let lead = move || {
        let t = t();
        if manages() {
            t.organization_lead.to_owned()
        } else {
            format!("{}{}", t.organization_lead, t.only_your_email)
        }
    };
    let notice = move || {
        store.organization(|page| page.notice().cloned()).map(|notice| match notice {
            OrganizationNotice::Readmitted(username) => {
                let title = move || {
                    let (before, between, after) = t().readmitted;
                    format!("{before}{username}{between}{}{after}", store.organization_name())
                };
                view! { <TextNotice title=title detail=move || t().readmitted_detail.to_owned() dot="dot member"/> }.into_any()
            }
            OrganizationNotice::RoleChanged { username, role } => {
                let mine = store.organization(|page| page.me() == username);
                view! { <RoleChangedNotice username=username role=role mine=mine/> }.into_any()
            }
            OrganizationNotice::RoleRefused { username, refusal } => {
                view! { <RoleRefusedNotice username=username refusal=refusal/> }.into_any()
            }
            OrganizationNotice::Renamed => {
                let title = move || {
                    let (before, after) = t().rename_organization.renamed;
                    format!("{before}{}{after}", store.organization_name())
                };
                view! { <TextNotice title=title detail=move || t().rename_organization.renamed_detail.to_owned() dot="dot member"/> }.into_any()
            }
            OrganizationNotice::Expelled(username) => view! { <ExpelledNotice username=username/> }.into_any(),
            OrganizationNotice::OwnerMustTransfer => view! {
                <TextNotice
                    title=move || t().leave_organization.owner.title.to_owned()
                    detail=move || t().leave_organization.owner_detail_become.to_owned()
                    dot="dot ro"/>
            }.into_any(),
            OrganizationNotice::ChangedMeanwhile => view! { <NoticeBox notice=move || t().changed_meanwhile dot="dot signal"/> }.into_any(),
            OrganizationNotice::NotAllowed => view! { <NoticeBox notice=move || t().not_allowed dot="dot signal"/> }.into_any(),
            OrganizationNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
        })
    };
    let rail = move || {
        manages().then(|| {
            let filter = move || store.organization(|page| Some(page.filter()));
            let button = move |which: MemberFilter| {
                let count = store.organization(|page| page.count(which));
                let label = move || match which {
                    MemberFilter::Active => t().filter_active,
                    MemberFilter::Expelled => t().filter_expelled,
                    MemberFilter::Left => t().leave_organization.filter,
                };
                view! {
                    <button class="filter" type="button"
                        aria-pressed=move || (filter() == Some(which)).to_string()
                        on:click=move |_| store.send(Msg::MemberFilterChosen(which))>
                        <span>{label}</span><span>{count}</span>
                    </button>
                }
            };
            view! {
                <aside class="side">
                    <CodeBox
                        title=move || t().team_code
                        code=move || store.organization(|page| page.team_code().map(str::to_owned))
                        help=move || {
                            let (before, after) = t().team_code_help;
                            format!("{before}{}{after}", store.organization_name())
                        }
                        copied=move || store.organization(|page| page.copied()) == Some(CopyTarget::TeamCode)
                        failed=move || store.organization(|page| page.code_failed())
                        target=CopyTarget::TeamCode
                        regenerate=Msg::RegenerateTeamCodePressed
                    />
                    <div class="block">
                        <h2 class="label" id="state-title">{move || t().status}</h2>
                        <div class="filters" role="group" aria-labelledby="state-title">
                            {[MemberFilter::Active, MemberFilter::Left, MemberFilter::Expelled].map(button).collect_view()}
                        </div>
                    </div>
                </aside>
            }
        })
    };
    let table = move || {
        match store.organization(|page| page.members().clone()) {
        Loadable::Loading => view! { <div class="tray loading" aria-busy="true">"…"</div> }.into_any(),
        Loadable::Failed => view! {
            <div class="failed">
                <NoticeBox notice=move || t().members_failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>{move || t().retry}</button>
            </div>
        }
        .into_any(),
        Loadable::Loaded(_) => {
            let rows = store.organization(|page| {
                page.visible()
                    .into_iter()
                    .map(|member| {
                        // Someone else's actions, or one's own «Dejar de
                        // ser admin» (E18-4).
                        let actions = page.has_actions(member) || page.role_offer(member).is_some();
                        (member.clone(), actions, member.username == page.me())
                    })
                    .collect::<Vec<_>>()
            });
            view! {
                <table class="table">
                    <thead><tr class="label">
                        <th scope="col" class="first">{move || t().username}</th>
                        <th scope="col" class="wide-only">{move || t().email}</th>
                        <th scope="col" class="orgrole">{move || t().role}</th>
                        <th scope="col" class="state">{move || t().status}</th>
                        {move || manages().then(|| view! { <th scope="col" class="act"><span class="sr-only">{t().actions}</span></th> })}
                    </tr></thead>
                    <tbody>
                        {rows.into_iter().map(|(member, actions, mine)| view! { <Row member=member actions=actions mine=mine menu=menu/> }).collect_view()}
                    </tbody>
                </table>
            }
            .into_any()
        }
    }
    };
    view! {
        <TopBar/>
        <div class="page two" class:alone=move || !manages()>
            {rail}
            <main>
                <div class="head">
                    <div><h1>{name}</h1><p>{lead}</p></div>
                    {move || renames.get().then(|| view! {
                        <button class="btn second" type="button" on:click=move |_| store.send(Msg::RenameOrganizationPressed)>
                            {move || t().rename_organization.button}
                        </button>
                    })}
                </div>
                <OwnershipStatus offered=true/>
                <div class="status" role="status">{notice}</div>
                {table}
                <OrganizationProjects/>
                <Leave/>
            </main>
        </div>
        <RowMenu menu=menu/>
        <Dialog/>
    }
}

#[component]
fn Row(
    member: OrganizationMember,
    actions: bool,
    mine: bool,
    menu: RwSignal<Option<(String, f64, f64)>>,
) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let role = member.role;
    let username = member.username.clone();
    // The rows are drawn again whenever the list changes.
    let manages = store.organization(|page| page.manages());
    let action = if !actions {
        ().into_any()
    } else if member.expelled {
        let username = username.clone();
        let busy = {
            let username = username.clone();
            move || store.organization(|page| page.readmitting() == Some(username.as_str()))
        };
        view! {
            <button class="link-act" type="button" aria-disabled=move || busy().to_string()
                on:click=move |_| store.send(Msg::ReadmitPressed(username.clone()))>
                {move || t().readmit}
            </button>
        }
        .into_any()
    } else {
        let username = username.clone();
        let open = {
            let username = username.clone();
            move || menu.with(|menu| menu.as_ref().is_some_and(|(who, _, _)| *who == username))
        };
        let label = {
            let username = username.clone();
            move || format!("{}{username}", t().actions_of)
        };
        view! {
            <button class="more" type="button" aria-haspopup="menu" aria-label=label
                aria-expanded=move || open().to_string()
                on:click=move |ev: ev::MouseEvent| {
                    ev.stop_propagation();
                    let rect = ev
                        .current_target()
                        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
                        .map(|element| element.get_bounding_client_rect());
                    let width = window().inner_width().ok().and_then(|width| width.as_f64()).unwrap_or_default();
                    menu.update(|menu| {
                        *menu = match (menu.take(), rect) {
                            (Some((who, _, _)), _) if who == username => None,
                            (_, Some(rect)) => Some((username.clone(), rect.bottom() + 6.0, width - rect.right())),
                            _ => None,
                        };
                    });
                    if menu.with_untracked(Option::is_some) {
                        focus_first_item(".menu.row");
                    }
                }>
                <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true"><circle cx="3" cy="8" r="1.4"/><circle cx="8" cy="8" r="1.4"/><circle cx="13" cy="8" r="1.4"/></svg>
            </button>
        }
        .into_any()
    };
    let email = member.email.clone().unwrap_or_else(|| "—".to_owned());
    view! {
        <tr class:mine=mine class:gone=!member.is_present()>
            <th scope="row" class="first name">
                {username.clone()}
                {mine.then(|| view! { <span class="you">{move || t().you}</span> })}
                <span class="narrow-role">{move || t().organization_role(role)}</span>
            </th>
            <td class="wide-only muted">{email}</td>
            <td class="orgrole">{move || t().organization_role(role)}</td>
            <td class="state">
                <i class=if !member.is_present() || !member.active { "dot ro" } else { "dot member" }></i>
                {move || if member.expelled {
                    t().state_expelled
                } else if member.left {
                    t().leave_organization.state
                } else if member.active {
                    t().state_active
                } else {
                    // Their own decision, on the whole server (E1-10).
                    t().state_deactivated
                }}
            </td>
            {manages.then(|| view! { <td class="act">{action}</td> })}
        </tr>
    }
}

/// The button of the row whose menu is open.
const OPENER: &str = ".more[aria-expanded=\"true\"]";

/// The role of a person changed (E18-4). Said politely: the region around
/// it is a status.
#[component]
fn RoleChangedNotice(username: String, role: OrganizationRole, mine: bool) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let title = move || {
        if role == OrganizationRole::Admin {
            let (before, after) = t().now_admin;
            format!("{before}{username}{after}")
        } else if mine {
            t().you_are_no_longer_admin.to_owned()
        } else {
            let (before, after) = t().no_longer_admin;
            format!("{before}{username}{after}")
        }
    };
    view! {
        <div class="notice">
            <i class="dot member"></i>
            <span><b>{title}</b></span>
        </div>
    }
}

/// Expelled, or kept from coming back: with the team code they may still
/// sign up with another account, so a new one is offered (E18-9).
#[component]
fn ExpelledNotice(username: String) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let title = move || {
        let (before, between, after) = t().leave_organization.expelled;
        format!(
            "{before}{username}{between}{}{after}",
            store.organization_name()
        )
    };
    view! {
        <div class="notice">
            <i class="dot member"></i>
            <span>
                <b>{title}</b>
                {move || t().leave_organization.expelled_detail}
                <div class="notice-acts">
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::RegenerateTeamCodePressed)>
                        {move || t().leave_organization.new_code}
                    </button>
                </div>
            </span>
        </div>
    }
}

#[component]
fn RoleRefusedNotice(username: String, refusal: RoleRefusal) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let words = move || match refusal {
        RoleRefusal::OwnerDeactivated => None,
        RoleRefusal::AccountDeactivated => Some(t().account_deactivated),
        RoleRefusal::MemberExpelled => Some(t().member_expelled),
        RoleRefusal::TargetIsOwner => Some(t().target_is_owner),
        RoleRefusal::AccountNotFound => Some(t().account_not_found),
    };
    if refusal == RoleRefusal::OwnerDeactivated {
        return view! { <NoticeBox notice=move || t().owner_deactivated dot="dot signal"/> }
            .into_any();
    }
    let title = move || {
        words()
            .map(|((before, after), _)| format!("{before}{username}{after}"))
            .unwrap_or_default()
    };
    let detail = move || {
        words()
            .map(|(_, detail)| detail.to_owned())
            .unwrap_or_default()
    };
    view! { <TextNotice title=title detail=detail dot="dot signal"/> }.into_any()
}

/// The menu of a row: a one-time code, the admin role (E18-4), the
/// ownership (E18-5) or expelling the person; of who left, only keeping them
/// from coming back (E18-9). One's own row offers only to stop being admin.
#[component]
fn RowMenu(menu: RwSignal<Option<(String, f64, f64)>>) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    // What the open menu offers; it changes if the list does.
    let options = Memo::new(move |_| {
        let who = menu.with(|menu| menu.as_ref().map(|(who, _, _)| who.clone()))?;
        store.organization(|page| {
            page.visible()
                .into_iter()
                .find(|member| member.username == who)
                .map(|member| {
                    (
                        page.has_actions(member),
                        page.role_offer(member),
                        page.offers_reset_code(member),
                        member.left,
                    )
                })
        })
    });
    let transfers = Memo::new(move |_| {
        menu.with(|menu| menu.as_ref().map(|(who, _, _)| who.clone()))
            .is_some_and(|who| store.with(|app| app.offers_ownership(&who)))
    });
    move || {
        menu.get().zip(options.get()).map(|((username, top, right), (others, offer, code, left))| {
            let code_for = username.clone();
            let expel = username.clone();
            let role_for = username.clone();
            let owner_to_be = username.clone();
            let transfer_item = transfers.get().then(|| view! {
                <button role="menuitem" type="button" on:click=move |_| {
                    focus(OPENER);
                    menu.set(None);
                    store.send(Msg::TransferOwnershipPressed(owner_to_be.clone()));
                }>
                    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><path d="M2 5.5h11M10 2.5l3 3-3 3M14 10.5H3M6 7.5l-3 3 3 3"/></svg>
                    {move || t().ownership.transfer}
                </button>
            });
            // Nothing goes before «Expulsar» on the row of a member who
            // deactivated their account (E1-10).
            let separated = code || offer.is_some() || transfers.get();
            let role_item = offer.map(|role| {
                let mine = !others;
                view! {
                    <button role="menuitem" type="button" on:click=move |_| {
                        // As the other options: the focus goes back to the
                        // row's button.
                        focus(OPENER);
                        menu.set(None);
                        store.send(Msg::OrganizationRolePressed(role_for.clone(), role));
                    }>
                        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                            <circle cx="6" cy="5.5" r="3"/>
                            <path d="M1.5 14c.9-2.5 2.6-3.8 4.5-3.8"/>
                            <path d=if role == OrganizationRole::Admin { "M10 12h5M12.5 9.5v5" } else { "M10 12h5" }/>
                        </svg>
                        {move || match role {
                            OrganizationRole::Admin => t().make_admin,
                            _ if mine => t().step_down,
                            _ => t().remove_admin,
                        }}
                    </button>
                }
            });
            if !others {
                return view! {
                    <div class="menu row" role="menu"
                        style:top=format!("{top}px") style:right=format!("{right}px")
                        on:click=move |ev: ev::MouseEvent| ev.stop_propagation()
                        on:keydown=move |ev: ev::KeyboardEvent| menu_keys(&ev, ".menu.row")>
                        {role_item}
                    </div>
                }
                .into_any();
            }
            view! {
                // Placed through the element's style properties, not a
                // `style` attribute, which the Content-Security-Policy
                // refuses (D61).
                <div class="menu row" role="menu"
                    style:top=format!("{top}px") style:right=format!("{right}px")
                    on:click=move |ev: ev::MouseEvent| ev.stop_propagation()
                    on:keydown=move |ev: ev::KeyboardEvent| menu_keys(&ev, ".menu.row")>
                    {code.then(|| view! { <button role="menuitem" type="button" on:click=move |_| {
                        // The dialog gives the focus back to what had it:
                        // the row's button, not this option that goes away.
                        focus(OPENER);
                        menu.set(None);
                        store.send(Msg::ResetCodePressed(code_for.clone()));
                    }>
                        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><circle cx="5.5" cy="8" r="3"/><path d="M8.5 8h6M12.5 8v2.5M14.5 8v2"/></svg>
                        {move || t().one_time_code}
                    </button> })}
                    {role_item}
                    {transfer_item}
                    {separated.then(|| view! { <hr/> })}
                    <button role="menuitem" type="button" on:click=move |_| {
                        // The dialog gives the focus back to what had it:
                        // the row's button, not this option that goes away.
                        focus(OPENER);
                        menu.set(None);
                        store.send(Msg::ExpelPressed(expel.clone()));
                    }>
                        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><circle cx="6" cy="5.5" r="3"/><path d="M1.5 14c.9-2.5 2.6-3.8 4.5-3.8M10.5 10.5l4 4M14.5 10.5l-4 4"/></svg>
                        {move || if left {
                            t().leave_organization.keep_out.to_owned()
                        } else {
                            format!("{}{}", t().expel_from, store.organization_name())
                        }}
                    </button>
                </div>
            }
            .into_any()
        })
    }
}

/// Which dialog is open, to rebuild it only when another one opens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Open {
    #[default]
    None,
    Expel {
        username: String,
        left: bool,
    },
    ResetCode(String),
    ChangeRole(String, OrganizationRole),
    /// By name.
    Administer(String),
    Regenerate,
    Rename,
    Leave,
}

#[component]
fn Dialog() -> impl IntoView {
    let store = store();
    let open = Memo::new(move |_| {
        store.organization(|page| match page.dialog() {
            Some(OrganizationDialog::Expel { username, left, .. }) => Open::Expel {
                username: username.clone(),
                left: *left,
            },
            Some(OrganizationDialog::ResetCode { username, .. }) => {
                Open::ResetCode(username.clone())
            }
            Some(OrganizationDialog::ChangeRole { username, role, .. }) => {
                Open::ChangeRole(username.clone(), *role)
            }
            Some(OrganizationDialog::AdministerProject { project, .. }) => {
                Open::Administer(project.name.clone())
            }
            Some(OrganizationDialog::RegenerateTeamCode { .. }) => Open::Regenerate,
            Some(OrganizationDialog::Rename(_)) => Open::Rename,
            Some(OrganizationDialog::Leave(_)) => Open::Leave,
            None => Open::None,
        })
    });
    move || match open.get() {
        Open::None => ().into_any(),
        Open::Expel { username, left } => {
            view! { <ExpelDialog username=username left=left/> }.into_any()
        }
        Open::ResetCode(username) => view! { <ResetCodeDialog username=username/> }.into_any(),
        Open::ChangeRole(username, role) => {
            view! { <RoleDialog username=username role=role/> }.into_any()
        }
        Open::Administer(name) => view! { <AdministerDialog name=name/> }.into_any(),
        Open::Regenerate => view! { <RegenerateDialog/> }.into_any(),
        Open::Rename => view! { <RenameDialog/> }.into_any(),
        Open::Leave => view! { <LeaveWindow/> }.into_any(),
    }
}

fn dialog_sending() -> bool {
    store().organization(|page| page.dialog().is_some_and(OrganizationDialog::is_sending))
}

fn confirm(ev: ev::SubmitEvent) {
    ev.prevent_default();
    store().send(Msg::DialogConfirmed);
}

/// Of who `left` already, it keeps them from coming back (E18-9).
#[component]
fn ExpelDialog(username: String, left: bool) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let title = {
        let username = username.clone();
        move || {
            if left {
                let (before, after) = t().leave_organization.keep_out_title;
                format!("{before}{username}{after}")
            } else {
                format!("{}{username}", t().expel_title)
            }
        }
    };
    view! {
        <Modal title_id="org-title" help_id="org-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div>
                        <h2 id="org-title">{title}</h2>
                        <p id="org-help">{move || {
                            let (before, after) = if left {
                                t().leave_organization.keep_out_help
                            } else {
                                t().expel_help
                            };
                            format!("{before}{}{after}", store.organization_name())
                        }}</p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body"><p class="lead">{move || if left {
                    t().leave_organization.keep_out_lead
                } else {
                    t().expel_lead
                }}</p></div>
                <ConfirmFoot label=move || if left {
                    t().leave_organization.keep_out
                } else {
                    t().expel
                } sending=dialog_sending/>
            </form>
        </Modal>
    }
}

/// Confirm appointing, removing or stepping down (E18-4): it says what the
/// person will or will no longer be able to do.
#[component]
fn RoleDialog(username: String, role: OrganizationRole) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    // Decided once: the dialog is built for one person and role.
    let (mine, owner) = store.peek(|app| match app.screen() {
        Screen::Organization(page) => (
            page.me() == username,
            page.role() == OrganizationRole::Owner,
        ),
        _ => (false, false),
    });
    let label = move || match role {
        OrganizationRole::Admin => t().make_admin,
        _ if mine => t().step_down,
        _ => t().remove_admin,
    };
    let title = move || match role {
        OrganizationRole::Admin => format!("{}{username}", t().make_admin_title),
        _ if mine => t().step_down.to_owned(),
        _ => {
            let (before, after) = t().remove_admin_title;
            format!("{before}{username}{after}")
        }
    };
    let lead = move || {
        let (before, after) = match role {
            OrganizationRole::Admin if owner => t().make_admin_lead_owner,
            OrganizationRole::Admin => t().make_admin_lead,
            _ if mine => t().step_down_lead,
            _ => t().remove_admin_lead,
        };
        format!("{before}{}{after}", store.organization_name())
    };
    view! {
        <Modal title_id="org-title" help_id="org-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div><h2 id="org-title">{title}</h2></div>
                    <CloseButton/>
                </div>
                <div class="dlg-body"><p class="lead" id="org-help">{lead}</p></div>
                <ConfirmFoot label=label sending=dialog_sending/>
            </form>
        </Modal>
    }
}

#[component]
fn ResetCodeDialog(username: String) -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let language = move || store.with(|app| app.language());
    let state = move || {
        store.organization(|page| match page.dialog() {
            Some(OrganizationDialog::ResetCode { issued, notice, .. }) => (issued.clone(), *notice),
            _ => (None, None),
        })
    };
    let title = {
        let username = username.clone();
        move || format!("{}{username}", t().reset_code_title)
    };
    let help = {
        let username = username.clone();
        move || {
            if state().0.is_some() {
                t().reset_code_shown_help.to_owned()
            } else {
                let (before, after) = t().reset_code_dialog_help;
                format!("{before}{username}{after}")
            }
        }
    };
    let body = {
        let username = username.clone();
        move || {
            let (issued, notice) = state();
            match issued {
                Some(issued) => {
                    let username = username.clone();
                    let code = issued
                        .code
                        .as_bytes()
                        .chunks(8)
                        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let expires = move || {
                        let (date, hour) = time::date_and_time(&issued.expires_at, language());
                        let (before, between, after) = t().reset_code_expires;
                        format!(
                            "{before}{date}{between}{hour}{after}{username}{}",
                            t().reset_code_where
                        )
                    };
                    view! {
                        <div class="secret">
                            <span class="code-value">{code}</span>
                            <span>{expires}</span>
                        </div>
                    }
                    .into_any()
                }
                None => {
                    let username = username.clone();
                    view! {
                        <p class="lead">{move || t().reset_code_lead}</p>
                        {(notice == Some(ResetCodeNotice::OtherOrganization)).then(|| {
                            let username = username.clone();
                            view! {
                                <TextNotice
                                    title=move || { let (before, after) = t().other_organization; format!("{before}{username}{after}") }
                                    detail=move || t().other_organization_detail.to_owned()
                                    dot="dot signal"/>
                            }
                        })}
                        {match notice {
                            Some(ResetCodeNotice::Failed(failure)) => Some(view! { <FailureNotice failure=failure/> }),
                            _ => None,
                        }}
                    }
                    .into_any()
                }
            }
        }
    };
    let foot = move || {
        if state().0.is_some() {
            let copied =
                move || store.organization(|page| page.copied()) == Some(CopyTarget::ResetCode);
            view! {
                <div class="dlg-foot">
                    <span class="copied" role="status">{move || copied().then(|| view! { <i class="dot sm member"></i>{t().copied} })}</span>
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::CopyPressed(CopyTarget::ResetCode))>
                        <svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><rect x="4.5" y="4.5" width="8" height="8" rx="1.5"/><path d="M9.5 4.5V2.5a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2"/></svg>
                        {move || t().copy_code}
                    </button>
                    <button class="btn go" type="submit">{move || t().done}</button>
                </div>
            }
            .into_any()
        } else {
            view! { <ConfirmFoot label=move || t().generate_code sending=dialog_sending/> }
                .into_any()
        }
    };
    view! {
        <Modal title_id="org-title" help_id="org-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div><h2 id="org-title">{title}</h2><p id="org-help">{help}</p></div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">{body}</div>
                {foot}
            </form>
        </Modal>
    }
}

/// What the open window of the name says; nothing when it is not open.
fn rename_form<T: Default>(store: crate::store::Store, read: impl FnOnce(&RenameForm) -> T) -> T {
    store.organization(|page| match page.dialog() {
        Some(OrganizationDialog::Rename(form)) => read(form),
        _ => T::default(),
    })
}

/// Write a new name for the organization (E18-8).
#[component]
fn RenameDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let error = Memo::new(move |_| rename_form(store, RenameForm::name_error));
    let notice = Memo::new(move |_| rename_form(store, |form| form.notice().cloned()));
    let notice = move || {
        notice.get().map(|notice| match notice {
            RenameNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
            RenameNotice::ChangedMeanwhile(now) => {
                let detail = move || match &now {
                    Some(name) => {
                        let (before, after) = t().rename_organization.now_named;
                        format!("{before}{name}{after}")
                    }
                    None => t().rename_organization.check_name.to_owned(),
                };
                view! {
                    <TextNotice title=move || t().rename_organization.changed.to_owned() detail=detail dot="dot signal"/>
                }
                .into_any()
            }
        })
    };
    view! {
        <Modal title_id="org-title" help_id="org-help">
            <form class="join" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div>
                        <h2 id="org-title">{move || t().rename_organization.title}</h2>
                        <p id="org-help">{move || t().rename_organization.help}</p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">
                    <div class="field">
                        <label class="label" for="new-org-name">{move || t().organization_name}</label>
                        <input
                            id="new-org-name"
                            class="input"
                            autocomplete="organization"
                            autocapitalize="words"
                            autofocus
                            aria-invalid=move || error.get().is_some().to_string()
                            aria-describedby="new-org-name-msg"
                            readonly=dialog_sending
                            prop:value=move || rename_form(store, |form| form.name().to_owned())
                            on:input=move |ev| store.send(Msg::OrganizationNameChanged(event_target_value(&ev)))
                        />
                        <div id="new-org-name-msg">
                            {move || error.get().map(|error| {
                                let message = match error {
                                    NameError::Missing => t().organization_missing,
                                    NameError::TooLong => t().organization_name_too_long,
                                };
                                view! { <p class="err"><i class="dot sm signal"></i>{message}</p> }
                            })}
                        </div>
                    </div>
                    {notice}
                </div>
                <ConfirmFoot label=move || t().rename_organization.save sending=dialog_sending/>
            </form>
        </Modal>
    }
}

#[component]
fn RegenerateDialog() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    view! {
        <Modal title_id="org-title" help_id="org-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div><h2 id="org-title">{move || t().regenerate_team_title}</h2><p id="org-help">{move || t().code_stops}</p></div>
                    <CloseButton/>
                </div>
                <div class="dlg-body"><p class="lead">{move || {
                    let (before, after) = t().regenerate_team_lead;
                    format!("{before}{}{after}", store.organization_name())
                }}</p></div>
                <ConfirmFoot label=move || t().regenerate sending=dialog_sending/>
            </form>
        </Modal>
    }
}

/// «Salir de la organización» (E18-9, D109). The owner sees what to do first
/// in the place of the button.
#[component]
fn Leave() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let leaves = Memo::new(move |_| store.organization(|page| page.role().may_leave()));
    view! {
        <section class="section leave" aria-labelledby="leave-title">
            <div class="section-head">
                <div>
                    <h2 id="leave-title">{move || t().leave_organization.title}</h2>
                    <p>{move || t().leave_organization.help}</p>
                </div>
                {move || leaves.get().then(|| view! {
                    <button class="btn second" type="button" on:click=move |_| store.send(Msg::LeaveOrganizationPressed)>
                        {move || t().leave_organization.title}
                    </button>
                })}
            </div>
            {move || (!leaves.get()).then(|| view! {
                <NoticeBox notice=move || t().leave_organization.owner dot="dot ro"/>
            })}
        </section>
    }
}

/// What the open window to leave says; nothing when it is not open.
fn leave_dialog<T: Default>(store: crate::store::Store, read: impl FnOnce(&LeaveDialog) -> T) -> T {
    store.organization(|page| match page.dialog() {
        Some(OrganizationDialog::Leave(window)) => read(window),
        _ => T::default(),
    })
}

/// Says what leaving does, and the projects that pass to the owner.
#[component]
fn LeaveWindow() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let projects =
        Memo::new(move |_| leave_dialog(store, |window| Some(window.projects().clone())));
    let notice = Memo::new(move |_| leave_dialog(store, LeaveDialog::notice));
    let waiting = move || !leave_dialog(store, LeaveDialog::is_ready);
    let passing = move || {
        projects.get().map(|projects| match projects {
            Loadable::Loading => {
                view! { <p class="lead">{move || t().leave_organization.checking}</p> }.into_any()
            }
            Loadable::Failed => {
                view! { <p class="lead">{move || t().leave_organization.projects_unknown}</p> }
                    .into_any()
            }
            Loadable::Loaded(projects) if projects.is_empty() => ().into_any(),
            Loadable::Loaded(projects) => view! {
                <div>
                    <p class="lead">{move || t().leave_organization.projects}</p>
                    <ul class="consequences passing">
                        {projects.into_iter().map(|project| view! {
                            <li><b>{project.name}</b>" · "{project.key}</li>
                        }).collect_view()}
                    </ul>
                </div>
            }
            .into_any(),
        })
    };
    view! {
        <Modal title_id="org-title" help_id="org-help">
            <form class="confirm" novalidate on:submit=confirm>
                <div class="dlg-head">
                    <div>
                        <h2 id="org-title">{move || {
                            let (before, after) = t().leave_organization.window_title;
                            format!("{before}{}{after}", store.organization_name())
                        }}</h2>
                        <p id="org-help">{move || t().leave_organization.window_help}</p>
                    </div>
                    <CloseButton/>
                </div>
                <div class="dlg-body">
                    <ul class="consequences">
                        {move || t().leave_organization.consequences.map(|line| view! { <li>{line}</li> }).collect_view()}
                        <li>{move || if leave_dialog(store, LeaveDialog::is_the_only_one) {
                            t().leave_organization.only_one
                        } else {
                            t().leave_organization.others
                        }}</li>
                    </ul>
                    <div role="status">{passing}</div>
                    {move || notice.get().map(|notice| match notice {
                        LeaveNotice::ChangedMeanwhile => {
                            view! { <NoticeBox notice=move || t().leave_organization.changed dot="dot signal"/> }.into_any()
                        }
                        LeaveNotice::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
                    })}
                </div>
                <ConfirmFoot label=move || t().leave_organization.title sending=waiting/>
            </form>
        </Modal>
    }
}
