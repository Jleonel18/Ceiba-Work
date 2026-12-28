//! The tab «Asistente» of a project (E14-1 to E14-4, E14-8, D76, D81): connecting the
//! AI, for who configures it, and the conversation with it.

use ceiba_ui::Msg;
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::ai::{AiKeyError, AiNotice, IdeaCard, IdeaState};
use leptos::ev;
use leptos::prelude::*;

use super::board::{type_class, type_name};
use super::{FailureNotice, NoticeBox, Spinner, store};
use crate::texts::{AiTexts, Around};

/// What a person has to know of a provider. Names, the same in every
/// language.
#[derive(Clone, Copy, PartialEq)]
struct ProviderFacts {
    name: &'static str,
    /// Who receives what is sent.
    company: &'static str,
    /// Where it gives the keys.
    site: &'static str,
    keys: &'static str,
}

fn provider_facts(id: &str) -> Option<ProviderFacts> {
    let (name, company, site, keys) = match id {
        "claude" => (
            "Claude",
            "Anthropic",
            "Claude Platform",
            "https://platform.claude.com/settings/keys",
        ),
        "openai" => (
            "OpenAI",
            "OpenAI",
            "OpenAI Platform",
            "https://platform.openai.com/api-keys",
        ),
        "gemini" => (
            "Gemini",
            "Google",
            "Google AI Studio",
            "https://aistudio.google.com/apikey",
        ),
        "deepseek" => (
            "DeepSeek",
            "DeepSeek",
            "DeepSeek Platform",
            "https://platform.deepseek.com/api_keys",
        ),
        _ => return None,
    };
    Some(ProviderFacts {
        name,
        company,
        site,
        keys,
    })
}

fn around(words: Around, value: &str) -> String {
    format!("{}{value}{}", words.0, words.1)
}

/// The words of a model: by what it is good for, and its name today.
fn model_text(texts: &AiTexts, id: &str, name: &str) -> String {
    let kind = match id {
        "best" => texts.model_best,
        "balanced" => texts.model_balanced,
        "fast" => texts.model_fast,
        _ => return name.to_owned(),
    };
    format!("{kind} ({name})")
}

#[component]
pub fn AiTab() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    #[derive(Clone, Copy, PartialEq, Default)]
    enum State {
        #[default]
        Loading,
        Failed,
        Configuring,
        NotConnected,
        Ready,
    }
    let state = Memo::new(move |_| {
        store.project(|page| match page.ai().state() {
            Loadable::Loading => State::Loading,
            Loadable::Failed => State::Failed,
            Loadable::Loaded(_) if page.ai().is_configuring() => State::Configuring,
            Loadable::Loaded(_) if page.ai().is_connected() => State::Ready,
            Loadable::Loaded(_) => State::NotConnected,
        })
    });
    let content = move || {
        match state.get() {
        State::Loading => {
            view! { <div class="tray loading" aria-busy="true">"…"</div> }.into_any()
        }
        State::Failed => view! {
            <div class="failed">
                <NoticeBox notice=move || t().load_failed dot="dot signal"/>
                <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryPressed)>
                    {move || store.texts().retry}
                </button>
            </div>
        }
        .into_any(),
        State::Configuring => view! { <Told/> <Connection/> }.into_any(),
        State::NotConnected => view! {
            <Told/>
            <NoticeBox notice=move || t().not_connected dot="dot ro"/>
        }
        .into_any(),
        State::Ready => view! { <Conversation/> }.into_any(),
    }
    };
    view! {
        <section class="section ai" aria-labelledby="ai-title">
            <div class="section-head">
                <div><h2 id="ai-title">{move || t().tab}</h2><p>{move || t().help}</p></div>
                {move || (state.get() == State::Ready).then(|| view! { <Model/> })}
            </div>
            {content}
        </section>
    }
}

/// Which model answers, with the settings for who may change them.
#[component]
fn Model() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    let name = move || store.project(|page| page.ai().model().map(|model| model.name.clone()));
    let may_configure = Memo::new(move |_| store.project(|page| page.ai().may_configure()));
    view! {
        <p class="ai-model">
            <i class="dot sm member"></i>{name}
            {move || may_configure.get().then(|| view! {
                <button class="link-act" type="button"
                    on:click=move |_| store.send(Msg::ConfigureAiPressed(true))>{t().settings}</button>
            })}
        </p>
    }
}

/// What happened to the last thing asked for.
#[component]
fn Told() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    let notice = Memo::new(move |_| store.project(|page| page.ai().notice().cloned()));
    let may_configure = move || store.project(|page| page.ai().may_configure());
    let content = move || {
        let notice = match notice.get()? {
            AiNotice::Failed(failure) => {
                return Some(view! { <FailureNotice failure=failure/> }.into_any());
            }
            other => other,
        };
        let dot = match notice {
            AiNotice::Connected => "dot member",
            AiNotice::Disconnected => "dot ro",
            _ => "dot signal",
        };
        let words = move || match notice {
            AiNotice::Connected => t().connected,
            AiNotice::Disconnected => t().disconnected,
            AiNotice::KeyRefused if may_configure() => t().key_refused_admin,
            AiNotice::KeyRefused => t().key_refused_member,
            AiNotice::NoCredit => t().no_credit,
            AiNotice::RateLimited => t().rate_limited,
            AiNotice::Declined => t().declined,
            AiNotice::Rejected => t().rejected,
            AiNotice::AnswerTooLong => t().answer_too_long,
            AiNotice::Preparing => t().preparing,
            AiNotice::QuestionTooLong => t().too_long,
            AiNotice::NotDownloaded => store.texts().plugins.not_downloaded,
            AiNotice::Unavailable | AiNotice::Failed(_) => t().unavailable,
        };
        // `NoticeBox` wants something it can copy.
        let words = Signal::derive(words);
        Some(view! { <NoticeBox notice=move || words.get() dot=dot/> }.into_any())
    };
    view! { <div class="status" role="status">{content}</div> }
}

// ---------- connecting it (E14-2) ----------

#[component]
fn Connection() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    let can_connect = Memo::new(move |_| {
        store.project(|page| page.ai().state().loaded().is_some_and(|ai| ai.can_connect))
    });
    let connected = Memo::new(move |_| store.project(|page| page.ai().is_connected()));
    let local = move || store.with(|app| app.is_local());
    move || {
        if can_connect.get() {
            view! { <ConnectionForm/> }.into_any()
        } else {
            let notice = move || {
                if local() {
                    t().no_key_local
                } else {
                    t().no_key
                }
            };
            // Without the key it can still be disconnected, or left as it is.
            view! {
                <NoticeBox notice=notice dot="dot signal"/>
                {move || connected.get().then(|| view! {
                    <div class="ai-disconnect"><Cancel/></div>
                    <Disconnection/>
                })}
            }
            .into_any()
        }
    }
}

/// Leaves the settings as they were.
#[component]
fn Cancel() -> impl IntoView {
    let store = store();
    view! {
        <button class="btn second" type="button"
            on:click=move |_| store.send(Msg::ConfigureAiPressed(false))>{move || store.texts().ai.cancel}</button>
    }
}

/// «Desconectar», which asks to be confirmed.
#[component]
fn Disconnection() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    let confirming = Memo::new(move |_| store.project(|page| page.ai().is_confirming()));
    let disconnecting = move || store.project(|page| page.ai().is_disconnecting());
    view! {
        <div class="ai-disconnect">
            {move || if confirming.get() {
                view! {
                    <p>{t().confirm}</p>
                    <button class="btn second small" type="button" aria-disabled=move || disconnecting().to_string()
                        on:click=move |_| store.send(Msg::DisconnectAiConfirmed)>{t().disconnect}</button>
                    <button class="link-act" type="button"
                        on:click=move |_| store.send(Msg::DisconnectAiCancelled)>{t().keep}</button>
                }.into_any()
            } else {
                view! {
                    <button class="link-act" type="button"
                        on:click=move |_| store.send(Msg::DisconnectAiPressed)>{t().disconnect}</button>
                }.into_any()
            }}
        </div>
    }
}

#[component]
fn ConnectionForm() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    let saving = move || store.project(|page| page.ai().is_saving());
    let connected = Memo::new(move |_| store.project(|page| page.ai().is_connected()));
    let key_error = move || store.project(|page| page.ai().key_error());
    let models = Memo::new(move |_| {
        store.project(|page| {
            let provider = page.ai().chosen_provider();
            provider
                .map(|provider| provider.models.clone())
                .unwrap_or_default()
        })
    });
    let providers = Memo::new(move |_| {
        store.project(|page| {
            let ai = page.ai().state().loaded();
            let providers = ai.into_iter().flat_map(|ai| &ai.providers);
            providers
                .map(|provider| provider.id.clone())
                .collect::<Vec<_>>()
        })
    });
    let provider = Memo::new(move |_| {
        store.project(|page| {
            let provider = page.ai().chosen_provider();
            provider
                .map(|provider| provider.id.clone())
                .unwrap_or_default()
        })
    });
    // One the interface does not know yet has no words of its own.
    let facts = Memo::new(move |_| provider.with(|id| provider_facts(id)));
    let name = move || {
        facts
            .get()
            .map_or_else(|| provider.get(), |facts| facts.name.to_owned())
    };
    let company = move || {
        facts
            .get()
            .map_or_else(|| provider.get(), |facts| facts.company.to_owned())
    };
    let keeps_key = Memo::new(move |_| store.project(|page| page.ai().keeps_key()));
    let chosen = Memo::new(move |_| {
        store.project(|page| {
            page.ai()
                .chosen_model()
                .map(|model| model.id.clone())
                .unwrap_or_default()
        })
    });
    let wrong = |text: String| view! { <p class="err"><i class="dot sm signal"></i>{text}</p> };
    view! {
        <form class="formcard" novalidate on:submit=move |ev: ev::SubmitEvent| {
            ev.prevent_default();
            store.send(Msg::SaveAiPressed);
        }>
            <h3>{move || if connected.get() { t().settings } else { t().connect_title }}</h3>
            <div class="field">
                <label class="label" for="ai-provider">{move || t().provider}</label>
                <select class="input" id="ai-provider" aria-describedby="ai-terms" disabled=saving
                    on:change=move |ev| store.send(Msg::AiProviderChosen(event_target_value(&ev)))>
                    {move || providers.get().into_iter().map(|id| {
                        let name = provider_facts(&id).map_or_else(|| id.clone(), |facts| facts.name.to_owned());
                        let id = StoredValue::new(id);
                        view! {
                            <option value=id.get_value() selected=move || provider.get() == *id.read_value()>{name}</option>
                        }
                    }).collect_view()}
                </select>
            </div>
            <p class="ai-terms" id="ai-terms">
                {move || around(t().terms, &company())}
                {move || (provider.get() == "gemini").then(|| format!(" {}", t().terms_gemini))}
            </p>
            <div class="field">
                <label class="label" for="ai-key">{move || around(t().key, &name())}</label>
                <input class="input" id="ai-key" type="password" autocomplete="off"
                    aria-invalid=move || key_error().is_some().to_string()
                    aria-describedby="ai-key-msg"
                    readonly=saving
                    prop:value=move || store.project(|page| page.ai().key().to_owned())
                    on:input=move |ev| store.send(Msg::AiKeyTyped(event_target_value(&ev)))/>
                <div id="ai-key-msg">
                    {move || match key_error() {
                        Some(AiKeyError::Missing) => wrong(t().key_missing.to_owned()).into_any(),
                        Some(AiKeyError::Refused) => wrong(around(t().key_wrong, &name())).into_any(),
                        None => view! {
                            <p class="help">{if keeps_key.get() { t().key_stays } else { t().key_help }}</p>
                        }.into_any(),
                    }}
                </div>
                {move || facts.get().map(|facts| view! {
                    <a class="new-token" href=facts.keys target="_blank" rel="noopener noreferrer">
                        {around(t().key_link, facts.site)}<span class="sr-only">" "{store.texts().github.new_tab}</span>
                    </a>
                })}
            </div>
            <div class="field">
                <label class="label" for="ai-model">{move || t().model}</label>
                <select class="input" id="ai-model" aria-describedby="ai-model-msg" disabled=saving
                    on:change=move |ev| store.send(Msg::AiModelChosen(event_target_value(&ev)))>
                    {move || models.get().into_iter().map(|model| {
                        let id = StoredValue::new(model.id);
                        view! {
                            <option value=id.get_value() selected=move || chosen.get() == *id.read_value()>
                                {move || model_text(t(), &id.read_value(), &model.name)}
                            </option>
                        }
                    }).collect_view()}
                </select>
                <p class="help" id="ai-model-msg">
                    {move || t().model_help}
                    {move || (provider.get() == "claude").then(|| format!(" {}", t().model_help_claude))}
                </p>
            </div>
            <div class="foot">
                <button class="btn go" type="submit" aria-disabled=move || saving().to_string()>
                    {move || if saving() {
                        view! { <Spinner/> {t().checking} }.into_any()
                    } else if connected.get() {
                        t().save.into_any()
                    } else {
                        t().connect.into_any()
                    }}
                </button>
                {move || connected.get().then(|| view! { <Cancel/> })}
            </div>
            {move || connected.get().then(|| view! { <Disconnection/> })}
        </form>
    }
}

// ---------- the conversation (E14-1, E14-3, E14-4) ----------

#[component]
fn Conversation() -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    let count = Memo::new(move |_| store.project(|page| page.ai().exchanges().len()));
    let asking = Memo::new(move |_| store.project(|page| page.ai().asking().map(str::to_owned)));
    let started = Memo::new(move |_| count.get() > 0 || asking.with(Option::is_some));
    let waiting = NodeRef::<leptos::html::Li>::new();
    // The question goes to the top of what is seen, so its answer is read
    // from its beginning.
    Effect::new(move |_| {
        if asking.with(Option::is_some)
            && let Some(element) = waiting.get()
        {
            element.scroll_into_view();
        }
    });
    let offered = move || {
        let t = t();
        [t.ask_project, t.ask_sprint, t.ask_ideas].map(|(label, question)| {
            view! {
                <button class="btn second" type="button"
                    on:click=move |_| store.send(Msg::AskAiAbout(question.to_owned()))>{label}</button>
            }
        })
    };
    view! {
        {move || (!started.get()).then(|| view! {
            <div class="ai-start"><p>{t().start}</p><div>{offered()}</div></div>
        })}
        <ol class="ai-said" role="log" aria-label=move || t().conversation>
            <For each=move || 0..count.get() key=|at| *at let:at>
                <Said at/>
            </For>
            {move || asking.get().map(|question| view! {
                <li node_ref=waiting>
                    <p class="ai-question"><span class="sr-only">{t().you}": "</span>{question}</p>
                    <p class="ai-thinking" aria-busy="true"><Spinner/>{t().thinking}</p>
                </li>
            })}
        </ol>
        <Told/>
        <Composer started/>
    }
}

/// A question and its answer. What was said does not change; its ideas do.
#[component]
fn Said(at: usize) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    let said = store.project(|page| {
        let said = page.ai().exchanges().get(at)?;
        let answer = crate::markdown::to_html(said.text());
        Some((said.question().to_owned(), answer, said.left_out()))
    });
    let (question, answer, left_out) = said.unwrap_or_default();
    let ideas = Memo::new(move |_| {
        store.project(|page| {
            let said = page.ai().exchanges().get(at);
            said.map(|said| said.ideas().to_vec()).unwrap_or_default()
        })
    });
    let writes = Memo::new(move |_| store.project(|page| page.writes()));
    let cards = move || {
        let ideas = ideas.get();
        (!ideas.is_empty()).then(|| {
            view! {
                <ul class="ai-ideas" aria-label=t().ideas>
                    {ideas.into_iter().enumerate().map(|(place, card)| view! {
                        <Idea at place card writes=writes.get()/>
                    }).collect_view()}
                </ul>
            }
        })
    };
    view! {
        <li>
            <p class="ai-question"><span class="sr-only">{move || t().you}": "</span>{question}</p>
            <div class="ai-answer comment-body" inner_html=answer></div>
            {cards}
            {(left_out > 0).then(|| view! {
                <p class="help">{move || {
                    let (before, after) = t().left_out;
                    format!("{before}{left_out}{after}")
                }}</p>
            })}
        </li>
    }
}

/// An issue that could be created: only the person creates it (E14-1).
#[component]
fn Idea(at: usize, place: usize, card: IdeaCard, writes: bool) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    let idea = card.idea().clone();
    let state = match card.state() {
        IdeaState::Created(key) => {
            let (before, after) = t().created;
            view! { <p class="state"><i class="dot sm member"></i>{format!("{before}{key}{after}")}</p> }
                .into_any()
        }
        IdeaState::Creating(_) => {
            view! { <p class="state"><Spinner/>{t().creating}</p> }.into_any()
        }
        IdeaState::Proposed | IdeaState::Failed(_) if !writes => ().into_any(),
        other => {
            let failed = matches!(other, IdeaState::Failed(_));
            view! {
                {failed.then(|| view! {
                    <p class="err" role="alert"><i class="dot sm signal"></i>{t().create_failed}</p>
                })}
                <button class="btn second small" type="button"
                    on:click=move |_| store.send(Msg::CreateIdeaPressed(at, place))>{t().create}</button>
            }
            .into_any()
        }
    };
    let described = !idea.description.trim().is_empty();
    view! {
        <li>
            <p><span class=type_class(idea.issue_type)>{type_name(idea.issue_type)}</span></p>
            <h3>{idea.title}</h3>
            {described.then(|| view! {
                <div class="comment-body" inner_html=crate::markdown::to_html(&idea.description)></div>
            })}
            <div class="acts" role="status">{state}</div>
        </li>
    }
}

#[component]
fn Composer(started: Memo<bool>) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    let asking = Memo::new(move |_| store.project(|page| page.ai().asking().is_some()));
    view! {
        <form class="ai-ask" on:submit=move |ev: ev::SubmitEvent| {
            ev.prevent_default();
            store.send(Msg::AskAiPressed);
        }>
            <label class="label" for="ai-question">{move || t().question}</label>
            <textarea class="input area" id="ai-question" rows="3" maxlength="4000"
                placeholder=move || t().question_example
                readonly=asking
                prop:value=move || store.project(|page| page.ai().question().to_owned())
                on:input=move |ev| store.send(Msg::AiQuestionTyped(event_target_value(&ev)))
                on:keydown=move |ev: ev::KeyboardEvent| {
                    // Enter asks; with Shift it is a new line, and while a
                    // letter is being composed it is of the keyboard.
                    if ev.key() == "Enter" && !ev.shift_key() && !ev.is_composing() {
                        ev.prevent_default();
                        store.send(Msg::AskAiPressed);
                    }
                }></textarea>
            <div class="foot">
                <button class="btn go" type="submit" aria-disabled=asking>{move || t().ask}</button>
                {move || (started.get() && !asking.get()).then(|| view! {
                    <button class="link-act" type="button"
                        on:click=move |_| store.send(Msg::ForgetConversationPressed)>{t().forget}</button>
                })}
            </div>
            <p class="help">{move || t().fine_print}</p>
        </form>
    }
}

/// «Resumir con IA», in the panel of an issue (E14-3): it leads to the tab,
/// where the answer comes.
#[component]
pub fn SummarizeIssue(#[prop(into)] key: Signal<String>) -> impl IntoView {
    let store = store();
    let t = move || &store.texts().ai;
    let offered =
        Memo::new(move |_| store.project(|page| page.ai().is_on() && page.ai().is_connected()));
    let asking = Memo::new(move |_| store.project(|page| page.ai().asking().is_some()));
    let ask = move |_| {
        let (before, after) = t().summarize_question;
        let question = format!("{before}{}{after}", key.get_untracked());
        store.send(Msg::AskAiAbout(question));
    };
    move || {
        offered.get().then(|| {
            view! {
                <button class="btn second small ai-summarize" type="button" disabled=asking on:click=ask>
                    {move || if asking.get() {
                        view! { <Spinner/>{t().busy} }.into_any()
                    } else {
                        t().summarize.into_any()
                    }}
                </button>
            }
        })
    }
}
