//! The files of the issue whose panel is open (E4-6, D82): the name and the
//! size of each one, who attached it, a preview if it is an image and a link
//! to keep it. Whoever writes in the project also attaches and removes.

use ceiba_ui::gateway::{FileContent, IssueAttachment, IssueId, MAX_ATTACHMENT_BYTES};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::board::IssueAttachmentNotice;
use ceiba_ui::{Language, Msg};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use super::{FailureNotice, NoticeBox, Spinner, store};
use crate::http::attachment_url;
use crate::store::Store;

const INPUT: &str = "attach-file";

#[component]
pub fn Attachments() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().board.attachments;
    let attachments = Memo::new(move |_| {
        store.project(|page| {
            page.board()
                .panel()
                .map(|panel| panel.attachments().clone())
        })
    });
    let writes = Memo::new(move |_| store.project(|page| page.writes()));
    let attaching = Memo::new(move |_| {
        store.project(|page| {
            let panel = page.board().panel();
            panel.is_some_and(|panel| panel.is_attaching())
        })
    });
    let notice =
        Memo::new(move |_| store.project(|page| page.board().panel()?.attachment_notice()));
    // What is shown in place of the list, if anything: the list itself is
    // built once, so attaching or removing one never loads the others again.
    let list = Memo::new(move |_| match attachments.get() {
        None | Some(Loadable::Loading) => Loadable::Loading,
        Some(Loadable::Failed) => Loadable::Failed,
        Some(Loadable::Loaded(files)) => Loadable::Loaded(files.is_empty()),
    });
    view! {
        <section class="attachments" aria-labelledby="attachments-title">
            <h3 class="label" id="attachments-title">{move || t().title}</h3>
            {move || match list.get() {
                Loadable::Loading => view! { <p class="help">{t().loading}</p> }.into_any(),
                Loadable::Failed => view! {
                    <NoticeBox notice=move || t().load_failed dot="dot signal"/>
                    <button class="btn second" type="button"
                        on:click=move |_| store.send(Msg::RetryAttachmentsPressed)>
                        {store.texts().retry}
                    </button>
                }.into_any(),
                Loadable::Loaded(true) => view! { <p class="help">{t().empty}</p> }.into_any(),
                Loadable::Loaded(false) => view! {
                    <ul>
                        <For
                            each=move || match attachments.get() {
                                Some(Loadable::Loaded(files)) => files,
                                _ => Vec::new(),
                            }
                            key=|file| file.id.clone()
                            children=move |file| view! { <Attachment file writes/> }
                        />
                    </ul>
                }.into_any(),
            }}
            <div role="status">
                {move || notice.get().map(|notice| view! { <Told notice/> })}
            </div>
            {move || writes.get().then(|| view! {
                <div class="attach">
                    <input type="file" id=INPUT class="sr-only" aria-describedby="attach-limits"
                        disabled=move || attaching.get()
                        // Closing the picker without choosing must not reach
                        // the dialog, which would close the panel.
                        on:cancel=move |ev: ev::Event| ev.stop_propagation()
                        on:change=move |ev| chosen(store, &ev)/>
                    <label class="btn second small" for=INPUT
                        aria-disabled=move || attaching.get().to_string()>
                        {move || if attaching.get() {
                            view! { <Spinner/> {t().attaching} }.into_any()
                        } else {
                            t().attach.into_any()
                        }}
                    </label>
                    <span class="help" id="attach-limits">{move || t().limits}</span>
                </div>
            })}
        </section>
    }
}

/// Reads the chosen file and hands it over with the issue it was chosen
/// for. One that does not fit is not even read.
fn chosen(store: Store, ev: &ev::Event) {
    let Some(input) = ev
        .target()
        .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
    else {
        return;
    };
    let file = input.files().and_then(|files| files.get(0));
    // The same file can be chosen again, for example once made smaller.
    input.set_value("");
    let issue: Option<IssueId> =
        untrack(|| store.project(|page| page.board().panel().map(|panel| panel.issue().clone())));
    let (Some(file), Some(issue)) = (file, issue) else {
        return;
    };
    if file.size() > MAX_ATTACHMENT_BYTES as f64 {
        store.send(Msg::AttachmentRefused(
            issue,
            IssueAttachmentNotice::TooLarge,
        ));
        return;
    }
    spawn_local(async move {
        store.send(match JsFuture::from(file.array_buffer()).await {
            Ok(content) => {
                let content = js_sys::Uint8Array::new(&content).to_vec();
                Msg::AttachmentChosen(issue, file.name(), FileContent::new(&content))
            }
            Err(_) => Msg::AttachmentRefused(issue, IssueAttachmentNotice::Unreadable),
        });
    });
}

#[component]
fn Attachment(file: IssueAttachment, writes: Memo<bool>) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().board.attachments;
    // Where it is does not change while its panel is open.
    let address = |download| -> Option<String> {
        untrack(|| {
            let organization =
                store.with(|app| app.session().map(|session| session.organization.id.clone()))?;
            store.project(|page| {
                let issue = page.board().panel()?.issue();
                let project = &page.project().id;
                Some(attachment_url(
                    &organization,
                    project,
                    issue,
                    &file.id,
                    download,
                ))
            })
        })
    };
    let preview = file.image.then(|| address(false)).flatten();
    let download = address(true);
    let by = file.uploader.clone();
    let uploader = move || {
        store
            .project(|page| match page.members() {
                Loadable::Loaded(members) => members
                    .iter()
                    .find(|member| member.account_id == by)
                    .map(|member| member.username.clone()),
                _ => None,
            })
            .unwrap_or_else(|| store.texts().board.unknown_account.to_owned())
    };
    let size = file.size;
    let id = StoredValue::new(file.id);
    let name = StoredValue::new(file.file_name);
    let confirming = Memo::new(move |_| {
        store.project(|page| {
            let panel = page.board().panel();
            panel.is_some_and(|panel| panel.removing() == Some(id.read_value().as_str()))
        })
    });
    let removing = Memo::new(move |_| {
        store.project(|page| {
            let panel = page.board().panel();
            panel.is_some_and(|panel| panel.is_removing_attachment())
        })
    });
    // Several files have the same button: each says of which.
    let of_this = move |what: &str| format!("{what}: {}", name.read_value());
    view! {
        <li>
            {preview.map(|address| view! {
                <img src=address loading="lazy" decoding="async"
                    alt=move || format!("{}{}", t().preview_of, name.read_value())/>
            })}
            <p class="file-name">{name.get_value()}</p>
            <p class="help">
                {move || size_text(size, store.with(|app| app.language()))} " · " {uploader}
            </p>
            {move || if confirming.get() && writes.get() {
                view! {
                    <p class="confirm">{t().confirm}</p>
                    <div class="file-actions">
                        <button class="btn second small" type="button"
                            disabled=move || removing.get()
                            on:click=move |_| store.send(Msg::AttachmentRemoveConfirmed)>
                            {t().remove_confirmed}
                        </button>
                        <button class="link-act" type="button"
                            disabled=move || removing.get()
                            on:click=move |_| store.send(Msg::AttachmentRemoveCancelled)>
                            {t().keep}
                        </button>
                    </div>
                }.into_any()
            } else {
                view! {
                    <div class="file-actions">
                        // The server says it is to be kept: the page stays.
                        <a class="link-act" href=download.clone() aria-label=of_this(t().download)>
                            {t().download}
                        </a>
                        {writes.get().then(|| view! {
                            <button class="link-act" type="button" aria-label=of_this(t().remove)
                                on:click=move |_| store.send(Msg::AttachmentRemovePressed(id.get_value()))>
                                {t().remove}
                            </button>
                        })}
                    </div>
                }.into_any()
            }}
        </li>
    }
}

#[component]
fn Told(notice: IssueAttachmentNotice) -> impl IntoView {
    use IssueAttachmentNotice as Told;
    let store = store();
    let words = move || {
        let t = &store.texts().board.attachments;
        match notice {
            Told::TooLarge => t.too_large,
            Told::Empty => t.file_empty,
            Told::NameInvalid => t.name_invalid,
            Told::NameTooLong => t.name_too_long,
            Told::TooMany => t.too_many,
            Told::OrganizationFull => t.organization_full,
            Told::Unreadable => t.unreadable,
            Told::Unreachable => t.unreachable,
            Told::RemovalUnreachable => t.removal_unreachable,
            Told::TooFast | Told::Failed(_) => store.texts().board.too_fast,
        }
    };
    match notice {
        Told::Failed(failure) => view! { <FailureNotice failure=failure/> }.into_any(),
        _ => view! { <NoticeBox notice=words dot="dot signal"/> }.into_any(),
    }
}

/// A size as people read it: `820 B`, `12 KB`, `1,5 MB`. Rounded up, so
/// that a file never says it weighs less than it does.
fn size_text(bytes: u64, language: Language) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * KB;
    if bytes < KB {
        return format!("{bytes} B");
    }
    if bytes <= MB - KB {
        return format!("{} KB", bytes.div_ceil(KB));
    }
    let tenths = (bytes * 10).div_ceil(MB);
    let separator = match language {
        Language::Spanish => ',',
        Language::English => '.',
    };
    match tenths % 10 {
        0 => format!("{} MB", tenths / 10),
        rest => format!("{}{separator}{rest} MB", tenths / 10),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_said_as_people_read_it() {
        let spanish = |bytes| size_text(bytes, Language::Spanish);
        assert_eq!(spanish(1), "1 B");
        assert_eq!(spanish(1023), "1023 B");
        assert_eq!(spanish(1024), "1 KB");
        assert_eq!(spanish(1025), "2 KB");
        assert_eq!(spanish(1024 * 1024 - 1), "1 MB");
        assert_eq!(spanish(1024 * 1024 * 3 / 2), "1,5 MB");
        assert_eq!(spanish(MAX_ATTACHMENT_BYTES), "10 MB");
        assert_eq!(size_text(1024 * 1024 * 3 / 2, Language::English), "1.5 MB");
    }
}
