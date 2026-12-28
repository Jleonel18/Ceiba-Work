//! The questions before founding the organization or opening the local
//! workspace, and the page «Plugins» (E11-4, D71), which also erases what a
//! plugin out of the choice had stored (E11-2, D79).

use ceiba_ui::Msg;
use ceiba_ui::gateway::{PluginInfo, WorkspaceUse};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::plugins::{PluginProgram, PluginsNotice, Step};
use leptos::ev;
use leptos::prelude::*;

use super::assistant::ConnectLink;
use super::entry::{BackButton, Split};
use super::{FailureNotice, NoticeBox, Spinner, TopBar, focus, store};

/// Where the guide to install a server is.
const GUIDE: &str = "github.com/Jleonel18/Ceiba-Work";

/// The two answers. In the page the one given is pressed; in the questions
/// answering goes on to the next one.
#[component]
fn Uses(show_answer: bool) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().plugins;
    let answer = move |workspace_use: WorkspaceUse, icon: &'static str| {
        let words = move || match workspace_use {
            WorkspaceUse::Personal => t().personal,
            WorkspaceUse::Team => t().team,
        };
        let pressed = move || {
            show_answer.then(|| {
                (store.picker(|picker| picker.workspace_use()) == Some(workspace_use)).to_string()
            })
        };
        view! {
            <button class="choice" type="button" aria-pressed=pressed
                on:click=move |_| store.send(Msg::UseChosen(workspace_use))>
                <svg width="24" height="24" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d=icon/></svg>
                <span><b>{move || words().title}</b><span>{move || words().detail}</span></span>
            </button>
        }
    };
    view! {
        <div class="choices">
            {answer(
                WorkspaceUse::Personal,
                "M10 10.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7ZM3.5 17c1.2-3 3.6-4.5 6.5-4.5s5.3 1.5 6.5 4.5",
            )}
            {answer(
                WorkspaceUse::Team,
                "M7.5 10a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM2 16.5c.9-2.7 3-4 5.5-4s4.6 1.3 5.5 4M12.5 4.3a3 3 0 0 1 0 5.4M15 12.9c1.5.6 2.5 1.8 3 3.6",
            )}
        </div>
    }
}

/// The plugins that go with the answer, to tick.
#[component]
fn PluginList() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().plugins;
    let state = Memo::new(move |_| {
        store.picker(|picker| match picker.catalogue() {
            Loadable::Loading => None,
            Loadable::Failed => Some(Err(())),
            Loadable::Loaded(_) => Some(Ok(picker.offered().cloned().collect::<Vec<_>>())),
        })
    });
    let saving = move || store.plugins(|page| page.is_saving());
    let row = move |plugin: PluginInfo| {
        let id = plugin.id.clone();
        let (apart, program_of) = (plugin.apart, plugin.id.clone());
        let words = {
            let id = id.clone();
            move || t().plugin(&id)
        };
        let name = {
            let (id, words) = (id.clone(), words.clone());
            move || words().map_or_else(|| id.clone(), |words| words.title.to_owned())
        };
        let checked = {
            let id = id.clone();
            move || store.picker(|picker| picker.is_chosen(&id))
        };
        let connects = {
            let id = id.clone();
            Memo::new(move |_| id == "mcp" && store.plugins(|page| page.connects_assistants()))
        };
        view! {
            <li>
                <label class="plugin">
                    <input type="checkbox" name=plugin.id prop:checked=checked disabled=saving
                        on:change=move |_| store.send(Msg::PluginToggled(id.clone()))/>
                    <span><b>{name}</b><span class="what">{move || words().map(|words| words.detail)}</span></span>
                    {(!plugin.ready).then(|| view! { <span class="coming">{move || t().coming}</span> })}
                </label>
                {move || connects.get().then(|| view! { <ConnectLink/> })}
                {apart.then(|| view! { <Program id=program_of/> })}
            </li>
        }
    };
    move || {
        match state.get() {
        None => view! { <div class="tray loading" aria-busy="true">"…"</div> }.into_any(),
        Some(Err(())) => view! {
            <div class="failed">
                <NoticeBox notice=move || t().load_failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPluginsPressed)>
                    {move || store.texts().retry}
                </button>
            </div>
        }
        .into_any(),
        Some(Ok(plugins)) => {
            let coming = plugins.iter().any(|plugin| !plugin.ready);
            view! {
                <ul class="plugins" role="list">{plugins.into_iter().map(row).collect_view()}</ul>
                <p class="plugins-note">{move || coming.then(|| t().coming_note)}</p>
            }
            .into_any()
        }
    }
    }
}

/// The program of a plugin that is downloaded (E11-5), under its row and out
/// of its label, so that the button does not tick it.
#[component]
fn Program(id: String) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().plugins;
    let id = StoredValue::new(id);
    let program = Memo::new(move |_| store.with(|app| app.plugin_program(&id.read_value())));
    let place = move || format!("program-{}", id.read_value());
    let button = move |words: Signal<&'static str>| {
        // With the name of the plugin: there may be several alike.
        let name = move || {
            let id = id.get_value();
            let plugin = t().plugin(&id).map_or(id, |words| words.title.to_owned());
            format!("{}: {plugin}", words.get())
        };
        view! {
            <button class="link-act" type="button" aria-label=name
                on:click=move |_| {
                    store.send(Msg::DownloadPluginPressed(id.get_value()));
                    // The button goes away: whoever uses the keyboard stays
                    // in the line that says how it goes.
                    focus(&format!("#{}", place()));
                }>
                {move || words.get()}
            </button>
        }
    };
    let download = Signal::derive(move || t().download);
    let again = Signal::derive(move || store.texts().retry);
    let content = move || {
        program.get().map(|program| match program {
            PluginProgram::OnSave => {
                view! { <span>{move || t().downloads_on_save}</span> }.into_any()
            }
            PluginProgram::Missing => view! {
                <span>{move || t().not_downloaded_yet}</span>
                {button(download)}
            }
            .into_any(),
            PluginProgram::Running => view! {
                <Spinner/> <span>{move || t().downloading}</span>
            }
            .into_any(),
            PluginProgram::Failed => view! {
                <span>{move || t().download_failed}</span>
                {button(again)}
            }
            .into_any(),
            PluginProgram::NotTrusted => view! {
                <span>{move || t().download_not_trusted}</span>
                {button(again)}
            }
            .into_any(),
        })
    };
    // Always there, so that what changes in it is announced.
    view! { <div class="program" role="status" id=place tabindex="-1">{content}</div> }
}

/// The questions of the first launch, one at a time.
#[component]
pub fn QuestionsScreen() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().plugins;
    let step = Memo::new(move |_| store.questions(|questions| Some(questions.step())));
    // Each question starts at its title, also for who does not see it.
    Effect::new(move |before: Option<Option<Step>>| {
        let now = step.get();
        if before.is_some_and(|before| before != now) {
            request_animation_frame(|| focus(".questions h1"));
        }
        now
    });
    let submit = move |ev: ev::SubmitEvent| {
        ev.prevent_default();
        store.send(Msg::QuestionsAnswered);
    };
    let top = (move || {
        step.get()
            .is_some_and(|step| step != Step::Use)
            .then(|| view! { <BackButton/> })
    })
    .into_any();
    let go_on = move || {
        if store.picker(|picker| picker.chosen().is_empty()) {
            t().go_on_without
        } else {
            t().go_on
        }
    };
    view! {
        <Split top=top>
            {move || match step.get() {
                Some(Step::Use) | None => view! {
                    <form class="questions" novalidate on:submit=move |ev| ev.prevent_default()>
                        <h1 tabindex="-1">{move || t().use_title}</h1>
                        <p class="sub">{move || t().use_sub}</p>
                        <Uses show_answer=false/>
                    </form>
                }
                .into_any(),
                Some(Step::Plugins) => view! {
                    <form class="questions" novalidate on:submit=submit>
                        <h1 tabindex="-1">{move || t().choose_title}</h1>
                        <p class="sub">{move || t().choose_sub}</p>
                        <PluginList/>
                        <button class="btn go wide" type="submit">{go_on}</button>
                    </form>
                }
                .into_any(),
                Some(Step::TeamNeedsServer) => view! {
                    <form class="questions" novalidate on:submit=move |ev: ev::SubmitEvent| {
                        ev.prevent_default();
                        store.send(Msg::UseChosen(WorkspaceUse::Personal));
                    }>
                        <h1 tabindex="-1">{move || t().server_title}</h1>
                        <p class="sub">{move || t().server_sub}</p>
                        <p class="server-guide">{move || t().server_guide}<code>{GUIDE}</code></p>
                        <button class="btn go wide" type="submit">{move || t().stay_personal}</button>
                    </form>
                }
                .into_any(),
            }}
        </Split>
    }
}

/// The plugins out of the choice that still have data, to erase it.
#[component]
fn KeptData() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().plugins;
    let kept = Memo::new(move |_| store.plugins(|page| page.kept().to_vec()));
    let erasing = move || store.plugins(|page| page.is_erasing());
    let row = move |id: String| {
        let id = StoredValue::new(id);
        let name = move || {
            let words = t().plugin(&id.read_value());
            words.map_or_else(|| id.get_value(), |words| words.title.to_owned())
        };
        let confirming =
            Memo::new(move |_| store.plugins(|page| page.is_confirming(&id.read_value())));
        view! {
            <li>
                <b>{name}</b>
                {move || if confirming.get() {
                    view! {
                        <p>{move || t().loses(&id.read_value())}</p>
                        <button class="btn second small" type="button" aria-disabled=move || erasing().to_string()
                            on:click=move |_| store.send(Msg::ErasePluginDataConfirmed)>{move || t().erase_confirm}</button>
                        <button class="link-act" type="button" aria-disabled=move || erasing().to_string()
                            on:click=move |_| store.send(Msg::ErasePluginDataCancelled)>{move || t().erase_keep}</button>
                    }.into_any()
                } else {
                    view! {
                        <button class="link-act" type="button" aria-label=move || format!("{}: {}", t().erase, name())
                            on:click=move |_| store.send(Msg::ErasePluginDataPressed(id.get_value()))>{move || t().erase}</button>
                    }.into_any()
                }}
            </li>
        }
    };
    move || {
        let kept = kept.get();
        (!kept.is_empty()).then(|| {
            view! {
                <section class="kept">
                    <h2>{move || t().kept_title}</h2>
                    <p class="plugins-note">{move || t().kept_lead}</p>
                    <ul role="list">{kept.into_iter().map(row).collect_view()}</ul>
                </section>
            }
        })
    }
}

/// The page «Plugins»: the same questions, to change the answers.
#[component]
pub fn PluginsScreen() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().plugins;
    let local = move || store.with(|app| app.is_local());
    let saving = move || store.plugins(|page| page.is_saving());
    let changes = move || store.plugins(|page| page.has_changes());
    // Before the use is answered there is nothing to tick.
    let answered = Memo::new(move |_| {
        store.picker(|picker| {
            picker.workspace_use().is_some() || !matches!(picker.catalogue(), Loadable::Loaded(_))
        })
    });
    let loaded = Memo::new(move |_| {
        store.picker(|picker| matches!(picker.catalogue(), Loadable::Loaded(_)))
    });
    let notice = move || {
        store
            .plugins(|page| page.notice())
            .map(|notice| match notice {
                PluginsNotice::Saved => {
                    view! { <NoticeBox notice=move || t().saved dot="dot member"/> }.into_any()
                }
                PluginsNotice::Erased => {
                    view! { <NoticeBox notice=move || t().erased dot="dot ro"/> }.into_any()
                }
                PluginsNotice::ChangedMeanwhile => {
                    view! { <NoticeBox notice=move || t().changed_meanwhile dot="dot signal"/> }
                        .into_any()
                }
                PluginsNotice::Failed(failure) => {
                    view! { <FailureNotice failure=failure/> }.into_any()
                }
            })
    };
    view! {
        <TopBar/>
        <div class="page alone">
            <main class="plugins-page">
                <div class="head">
                    <div><h1>{move || t().title}</h1><p>{move || t().lead}</p></div>
                </div>
                {move || (loaded.get() && !local()).then(|| view! {
                    <section>
                        <h2>{move || t().use_now}</h2>
                        <Uses show_answer=true/>
                    </section>
                })}
                {move || answered.get().then(|| view! {
                    <section>
                        <h2>{move || t().choose}</h2>
                        <PluginList/>
                    </section>
                })}
                <div class="status" role="status">{notice}</div>
                {move || (loaded.get() && answered.get()).then(|| view! {
                    <button class="btn go" class:idle=move || !changes() && !saving() type="button"
                        aria-disabled=move || (saving() || !changes()).to_string()
                        on:click=move |_| store.send(Msg::SavePluginsPressed)>
                        {move || if saving() {
                            view! { <Spinner/> {t().saving} }.into_any()
                        } else {
                            t().save.into_any()
                        }}
                    </button>
                })}
                <KeptData/>
            </main>
        </div>
    }
}
