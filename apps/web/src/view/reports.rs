//! The reports of a project (E10-1, D97): the burndown of a sprint, the
//! velocity of the last ones and where every issue is. The bars live in the
//! tables that say their numbers, so nothing has to be read off a bar.

use ceiba_ui::Msg;
use ceiba_ui::gateway::{Burndown, Progress, Reports, SprintVelocity, StatusGroup, Work};
use ceiba_ui::screens::account::Loadable;
use ceiba_ui::screens::reports::Measure;
use ceiba_ui::screens::timeline::Day;
use leptos::prelude::*;
use leptos::{ev, html};

use super::board::type_name;
use super::{NoticeBox, store};
use crate::texts::ReportsTexts;
use crate::time;

/// How many dates the horizontal axis names, at most: they fit on a phone.
const MOST_DATES: i32 = 5;

/// How far apart two of them are, at least, in hundredths of the width.
const CLOSEST_DATES: f64 = 15.0;

fn rt() -> &'static ReportsTexts {
    &store().texts().reports
}

/// «1 punto», «8 puntos».
fn amount(count: u32, measure: Measure, t: &ReportsTexts) -> String {
    let (one, many) = match measure {
        Measure::Points => t.point,
        Measure::Issues => t.issue,
    };
    format!("{count} {}", if count == 1 { one } else { many })
}

/// With one decimal, or none if it is a whole number.
fn decimal(number: f64, comma: bool) -> String {
    let text = format!("{number:.1}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    if comma {
        text.replace('.', ",")
    } else {
        text.to_owned()
    }
}

/// A share of a whole, as a width.
fn percent(part: f64, whole: f64) -> String {
    if whole > 0.0 {
        format!("{:.3}%", 100.0 * part / whole)
    } else {
        "0%".to_owned()
    }
}

/// What was left from an instant on, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Moment {
    at: f64,
    left: u32,
}

/// The lines of the vertical axis: how far apart, and the last one. Whole
/// numbers, at most four of them over the zero.
fn scale(most: u32) -> (u32, u32) {
    let mut unit = 1_u32;
    loop {
        for step in [unit, unit.saturating_mul(2), unit.saturating_mul(5)] {
            if step == u32::MAX || most <= step.saturating_mul(4) {
                return (step, most.div_ceil(step).max(1).saturating_mul(step));
            }
        }
        unit = unit.saturating_mul(10);
    }
}

/// A burndown placed in its chart.
#[derive(Debug, Clone, PartialEq)]
struct Plot {
    /// The first is the start of the sprint; never empty.
    moments: Vec<Moment>,
    /// When its last day ends.
    finish: f64,
    /// Until when it is known: when it was closed, or now.
    until: f64,
    step: u32,
    top: u32,
}

impl Plot {
    fn new(moments: Vec<Moment>, finish: f64, until: f64) -> Option<Self> {
        let last = moments.last()?.at;
        let (step, top) = scale(moments.iter().map(|one| one.left).max()?);
        Some(Self {
            moments,
            finish,
            until: until.max(last),
            step,
            top,
        })
    }

    fn start(&self) -> Moment {
        self.moments[0]
    }

    /// The right edge: the last day, or later if it went on.
    fn end(&self) -> f64 {
        self.finish.max(self.until)
    }

    /// From the left, in hundredths of the width.
    fn x(&self, at: f64) -> f64 {
        let from = self.start().at;
        let whole = self.end() - from;
        if whole > 0.0 {
            (100.0 * (at - from) / whole).clamp(0.0, 100.0)
        } else {
            0.0
        }
    }

    /// From the top, in hundredths of the height.
    fn y(&self, left: f64) -> f64 {
        100.0 - 100.0 * left / f64::from(self.top)
    }

    /// A step each time what is left changes: it does not come down little
    /// by little between two changes.
    fn line(&self) -> String {
        let start = self.start();
        let mut path = format!("M0 {:.3}", self.y(f64::from(start.left)));
        for moment in &self.moments[1..] {
            let (x, y) = (self.x(moment.at), self.y(f64::from(moment.left)));
            path.push_str(&format!("H{x:.3}V{y:.3}"));
        }
        path.push_str(&format!("H{:.3}", self.x(self.until)));
        path
    }

    /// From all of it at the start to nothing at the end of the last day.
    fn ideal_line(&self) -> Option<String> {
        let start = self.start();
        (self.finish > start.at).then(|| {
            let (y, x) = (self.y(f64::from(start.left)), self.x(self.finish));
            format!("M0 {y:.3}L{x:.3} 100")
        })
    }

    fn ideal_at(&self, at: f64) -> Option<f64> {
        let start = self.start();
        let whole = self.finish - start.at;
        (whole > 0.0)
            .then(|| f64::from(start.left) * (1.0 - (at - start.at) / whole).clamp(0.0, 1.0))
    }

    /// What was left then.
    fn left_at(&self, at: f64) -> u32 {
        self.moments
            .iter()
            .rev()
            .find(|moment| moment.at <= at)
            .unwrap_or(&self.moments[0])
            .left
    }

    /// The change closest to a place of the width, in hundredths.
    fn nearest(&self, x: f64) -> usize {
        let far = |moment: &Moment| (self.x(moment.at) - x).abs();
        self.moments
            .iter()
            .enumerate()
            .min_by(|(_, one), (_, other)| far(one).total_cmp(&far(other)))
            .map_or(0, |(index, _)| index)
    }
}

fn plot_of(burndown: &Burndown, measure: Measure) -> Option<Plot> {
    let moments = burndown
        .steps
        .iter()
        .filter_map(|step| {
            Some(Moment {
                at: time::millis(&step.at)?,
                left: measure.of(step.left),
            })
        })
        .collect();
    let finish = time::midnight(Day::parse(&burndown.end_date)?.plus(1));
    let until = match &burndown.closed_at {
        Some(closed) => time::millis(closed)?,
        None => js_sys::Date::now(),
    };
    Plot::new(moments, finish, until)
}

#[component]
fn BurndownChart(burndown: Burndown, measure: Measure) -> impl IntoView {
    let store = store();
    let language = move || store.with(|app| app.language());
    let plot = plot_of(&burndown, measure)?;
    let plot = StoredValue::new(plot);
    let area = NodeRef::<html::Div>::new();
    // The change the pointer or the arrows are on.
    let on = RwSignal::new(None::<usize>);
    let point = move |ev: ev::PointerEvent| {
        if let Some(area) = area.get_untracked() {
            let rect = area.get_bounding_client_rect();
            let along = (f64::from(ev.client_x()) - rect.left()) / rect.width().max(1.0);
            on.set(Some(plot.with_value(|plot| plot.nearest(100.0 * along))));
        }
    };
    let keys = move |ev: ev::KeyboardEvent| {
        let last = plot.with_value(|plot| plot.moments.len() - 1);
        let next = match (ev.key().as_str(), on.get_untracked()) {
            ("ArrowRight", at) => at.map_or(0, |at| (at + 1).min(last)),
            ("ArrowLeft", at) => at.map_or(last, |at| at.saturating_sub(1)),
            ("Home", _) => 0,
            ("End", _) => last,
            ("Escape", Some(_)) => {
                on.set(None);
                return;
            }
            _ => return,
        };
        ev.prevent_default();
        on.set(Some(next));
    };

    let now_left = plot.with_value(|plot| plot.left_at(plot.until));
    let closed_at = burndown.closed_at.clone();
    let end_date = burndown.end_date.clone();
    let headline = move || {
        let t = rt();
        let left = amount(now_left, measure, t);
        match &closed_at {
            Some(closed) => {
                let on = time::local(closed, language(), false);
                format!("{}: {left} · {} {on}", t.left_closed, t.closed)
            }
            None => {
                let on = time::civil(&end_date, language());
                format!("{}: {left} · {} {on}", t.left_now, t.ends)
            }
        }
    };
    let label = {
        let (headline, name) = (headline.clone(), burndown.sprint.name.clone());
        move || format!("{} · {name}. {}", rt().burndown, headline())
    };
    let rows = plot.with_value(|plot| {
        (0..=plot.top / plot.step)
            .map(|line| {
                let value = line * plot.step;
                let y = format!("{:.3}%", plot.y(f64::from(value)));
                view! { <span class="plot-row" style:top=y><i>{value}</i></span> }
            })
            .collect_view()
    });
    let dates = move || {
        plot.with_value(|plot| {
            let first = time::day_of(plot.start().at);
            // The last instant of the last day, not the first of the next.
            let days = time::day_of(plot.end() - 1.0).since(first).max(0);
            let every = days.div_euclid(MOST_DATES) + 1;
            let places: Vec<_> = (0..=days / every)
                .map(|index| first.plus(index * every))
                .map(|day| (day, plot.x(time::midnight(day))))
                .collect();
            // A sprint started late in the day: its first date would be
            // written over the second one.
            let crowded = places.get(1).is_some_and(|(_, x)| *x < CLOSEST_DATES);
            places
                .into_iter()
                .skip(usize::from(crowded))
                .map(|(day, x)| {
                    let name = time::short_day(day, language());
                    view! { <span style:left=format!("{x:.3}%")>{name}</span> }
                })
                .collect_view()
        })
    };
    let readout = move || {
        let at = on.get()?;
        plot.with_value(|plot| {
            let moment = *plot.moments.get(at)?;
            let t = rt();
            let x = plot.x(moment.at);
            let iso = &burndown.steps.get(at)?.at;
            let ideal = plot
                .ideal_at(moment.at)
                .map(|ideal| decimal(ideal, t.comma));
            Some(view! {
                <span class="plot-cross" style:left=format!("{x:.3}%")></span>
                <span class="plot-dot" style:left=format!("{x:.3}%")
                    style:top=format!("{:.3}%", plot.y(f64::from(moment.left)))></span>
                <div class="plot-tip" class:before={x > 50.0} style:left=format!("{x:.3}%")>
                    <p>{time::local(iso, language(), true)}</p>
                    <p><b>{moment.left}</b><span class="rp-key line"></span>{t.actual}</p>
                    {ideal.map(|ideal| view! {
                        <p><b>{ideal}</b><span class="rp-key ideal"></span>{t.ideal}</p>
                    })}
                </div>
            })
        })
    };
    let by_day = move || {
        plot.with_value(|plot| {
            let first = time::day_of(plot.start().at);
            let days = time::day_of(plot.until).since(first).max(0);
            (0..=days)
                .map(|after| {
                    let day = first.plus(after);
                    let night = time::midnight(day.plus(1)) - 1.0;
                    view! {
                        <tr>
                            <th scope="row">{time::civil(&day.iso(), language())}</th>
                            <td>{plot.left_at(night)}</td>
                        </tr>
                    }
                })
                .collect_view()
        })
    };
    let (line, ideal, start) =
        plot.with_value(|plot| (plot.line(), plot.ideal_line(), plot.start().left));
    Some(view! {
        <p class="figure">{headline}</p>
        <p class="rp-keys">
            <span><span class="rp-key line"></span>{move || rt().actual}</span>
            <span><span class="rp-key ideal"></span>{move || rt().ideal}</span>
        </p>
        <div class="plot">
            <div class="plot-area" node_ref=area tabindex="0" role="group"
                aria-label=label aria-describedby="burndown-help"
                on:pointermove=point on:pointerdown=point
                on:pointerleave=move |_| on.set(None)
                on:keydown=keys on:blur=move |_| on.set(None)>
                {rows}
                <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
                    {ideal.map(|ideal| view! { <path class="ideal" d=ideal/> })}
                    <path class="line" d=line/>
                </svg>
                <div aria-live="polite">{readout}</div>
            </div>
            <div class="plot-dates" aria-hidden="true">{dates}</div>
        </div>
        <p class="sr-only" id="burndown-help">{move || rt().chart_help}</p>
        <details class="plot-data">
            <summary>{move || rt().by_day}</summary>
            <table class="rtable">
                <thead><tr>
                    <th scope="col">{move || rt().day}</th>
                    <th scope="col">{move || rt().actual}</th>
                </tr></thead>
                <tbody>
                    <tr><th scope="row">{move || rt().at_start}</th><td>{start}</td></tr>
                    {by_day}
                </tbody>
            </table>
        </details>
    })
}

/// A table whose rows carry their bars under the name. The head of each
/// column shows which bar is its own.
#[component]
fn Bars(
    caption: Signal<&'static str>,
    /// The name of each column, and the class of its bar.
    columns: Vec<(Signal<&'static str>, &'static str)>,
    /// The name of each row, and its numbers with the class of their bars.
    rows: Vec<(String, Vec<(u32, &'static str)>)>,
    /// Whether the bars of a row follow one another or go one under the
    /// other.
    #[prop(default = false)]
    grouped: bool,
) -> impl IntoView {
    let length = |values: &[(u32, &str)]| {
        let lengths = values.iter().map(|(value, _)| f64::from(*value));
        if grouped {
            lengths.fold(0.0, f64::max)
        } else {
            lengths.sum()
        }
    };
    let whole = rows
        .iter()
        .map(|(_, values)| length(values))
        .fold(0.0, f64::max);
    let several = columns.len() > 1;
    view! {
        <table class="rtable with-bars" class:rp-grouped=grouped>
            <caption class="sr-only">{caption}</caption>
            <thead><tr>
                <th scope="col">{caption}</th>
                {columns.into_iter().map(|(name, class)| view! {
                    <th scope="col">
                        {several.then(|| view! { <span class=format!("rp-key rp-bar {class}")></span> })}
                        {name}
                    </th>
                }).collect_view()}
            </tr></thead>
            <tbody>
                {rows.into_iter().map(|(name, values)| {
                    let bars = values.iter().filter(|(value, _)| *value > 0)
                        .map(|(value, class)| view! {
                            <span class=format!("rp-bar {class}") style:width=percent(f64::from(*value), whole)></span>
                        })
                        .collect_view();
                    view! {
                        <tr>
                            <th scope="row">
                                {name}
                                <span class="rp-bars" aria-hidden="true">{bars}</span>
                            </th>
                            {values.iter().map(|(value, _)| view! { <td>{*value}</td> }).collect_view()}
                        </tr>
                    }
                }).collect_view()}
            </tbody>
        </table>
    }
}

fn text(pick: fn(&ReportsTexts) -> &'static str) -> Signal<&'static str> {
    let store = store();
    Signal::derive(move || pick(&store.texts().reports))
}

fn velocity_view(velocity: &[SprintVelocity], measure: Measure, average: Option<f64>) -> AnyView {
    let Some(average) = average else {
        return view! { <p class="help">{move || rt().no_velocity}</p> }.into_any();
    };
    let rows = velocity
        .iter()
        .map(|one| {
            let of = |work: Work| measure.of(work);
            (
                one.sprint.name.clone(),
                vec![(of(one.committed), "pending"), (of(one.completed), "done")],
            )
        })
        .collect();
    let average = move || {
        let t = rt();
        // The unit goes with the number as it is written.
        let unit = match (measure, average.to_bits() == 1.0_f64.to_bits()) {
            (Measure::Points, true) => t.point.0,
            (Measure::Points, false) => t.point.1,
            (Measure::Issues, true) => t.issue.0,
            (Measure::Issues, false) => t.issue.1,
        };
        format!("{}: {} {unit}", t.average, decimal(average, t.comma))
    };
    view! {
        <p class="figure">{average}</p>
        <Bars caption=text(|t| t.sprint) grouped=true rows
            columns=vec![(text(|t| t.committed), "pending"), (text(|t| t.completed), "done")]/>
    }
    .into_any()
}

#[component]
fn DistributionView(reports: Reports) -> impl IntoView {
    let store = store();
    let progress = || vec![(text(|t| t.open), "pending"), (text(|t| t.done), "done")];
    let counts = |progress: Progress| vec![(progress.open, "pending"), (progress.done, "done")];
    let by_status = reports
        .by_status
        .iter()
        .map(|share| {
            let class = if share.group == StatusGroup::Done {
                "done"
            } else {
                "pending"
            };
            (share.name.clone(), vec![(share.issues, class)])
        })
        .collect::<Vec<_>>();
    let people = reports.by_assignee;
    let types = reports.by_type;
    view! {
        <div class="rp-shares">
            <Bars caption=text(|t| t.by_status) rows=by_status
                columns=vec![(text(|t| t.total), "done")]/>
            {move || {
                let board = &store.texts().board;
                let rows = store.project(|page| {
                    people.iter().map(|(account, share)| {
                        let name = account.as_ref().map_or(board.unassigned, |account| {
                            page.person_name(account).unwrap_or(board.unknown_account)
                        });
                        (name.to_owned(), counts(*share))
                    }).collect()
                });
                view! { <Bars caption=text(|t| t.by_assignee) columns=progress() rows/> }
            }}
            {move || {
                let rows = types.iter()
                    .map(|(which, share)| (type_name(*which).to_owned(), counts(*share)))
                    .collect();
                view! { <Bars caption=text(|t| t.by_type) columns=progress() rows/> }
            }}
        </div>
    }
}

/// The sprint of the burndown and what the first two reports count.
#[component]
fn Choices(reports: Memo<Loadable<Reports>>, measure: Memo<Measure>) -> impl IntoView {
    let store = store();
    let chosen = move || {
        store.project(|page| {
            let sprint = page.reports().selected_sprint();
            sprint.unwrap_or_default().to_owned()
        })
    };
    let sprints = move || {
        reports.with(|reports| {
            let reports = reports.loaded()?;
            let options = reports.sprints.iter().map(|sprint| {
                let (id, name) = (sprint.id.clone(), sprint.name.clone());
                let selected = id == chosen();
                view! { <option value=id selected=selected>{name}</option> }
            });
            Some(options.collect_view())
        })
    };
    let button = move |which: Measure, label: fn(&ReportsTexts) -> &'static str| {
        view! {
            <button type="button" class="filter"
                aria-pressed=move || (measure.get() == which).to_string()
                on:click=move |_| store.send(Msg::MeasureChosen(which))>
                {move || label(rt())}
            </button>
        }
    };
    view! {
        <div class="report-tools">
            <label class="label" for="report-sprint">{move || rt().sprint}</label>
            <select id="report-sprint" class="select" prop:value=chosen
                on:change=move |ev| store.send(Msg::ReportedSprintChosen(event_target_value(&ev)))>
                {sprints}
            </select>
            <span class="label" id="report-measure">{move || rt().measure}</span>
            <div class="board-scope" role="group" aria-labelledby="report-measure">
                {button(Measure::Points, |t| t.points)}
                {button(Measure::Issues, |t| t.issues)}
            </div>
        </div>
    }
}

#[component]
pub fn ReportsTab() -> impl IntoView {
    let store = store();
    let t = move || store.texts();
    let reports = Memo::new(move |_| store.project(|page| page.reports().shown().clone()));
    let measure = Memo::new(move |_| store.project(|page| page.reports().measure()));
    let average = Memo::new(move |_| store.project(|page| page.reports().average_velocity()));
    let stale = Memo::new(move |_| store.project(|page| page.reports().is_stale()));
    let busy = Memo::new(move |_| store.project(|page| page.reports().is_loading()));
    let with_sprints = Memo::new(move |_| {
        reports.with(|reports| {
            reports
                .loaded()
                .is_some_and(|reports| !reports.sprints.is_empty())
        })
    });
    let retry = move || {
        view! {
            <button class="btn second" type="button" on:click=move |_| store.send(Msg::RetryReportsPressed)>
                {move || t().retry}
            </button>
        }
    };
    let sheets = move || match reports.get() {
        Loadable::Loading => {
            view! { <p class="loading" aria-busy="true">{move || rt().loading}</p> }.into_any()
        }
        Loadable::Failed => view! {
            <div class="failed">
                <NoticeBox notice=move || rt().failed dot="dot signal"/>
                {retry()}
            </div>
        }
        .into_any(),
        Loadable::Loaded(reports) => {
            let velocity = reports.velocity.clone();
            let burndown = reports.burndown.clone();
            let empty = reports.by_type.is_empty();
            view! {
                {move || match burndown.clone() {
                    Some(burndown) => {
                        let velocity = velocity.clone();
                        view! {
                            <section class="sheet">
                                <h3>{move || rt().burndown}{format!(" · {}", burndown.sprint.name)}</h3>
                                <BurndownChart burndown measure=measure.get()/>
                            </section>
                            <section class="sheet">
                                <h3>{move || rt().velocity}</h3>
                                {move || velocity_view(&velocity, measure.get(), average.get())}
                            </section>
                        }.into_any()
                    }
                    None => view! { <p class="help">{move || rt().no_sprints}</p> }.into_any(),
                }}
                <section class="sheet">
                    <h3>{move || rt().distribution}</h3>
                    {if empty {
                        view! { <p class="help">{move || rt().no_issues}</p> }.into_any()
                    } else {
                        view! { <DistributionView reports/> }.into_any()
                    }}
                </section>
            }
            .into_any()
        }
    };
    view! {
        <section class="section reports">
            <div class="section-head"><h2>{move || rt().tab}</h2></div>
            <div class="status" role="status">
                {move || stale.get().then(|| view! {
                    <div class="notice-row">
                        <NoticeBox notice=move || rt().stale dot="dot signal"/>
                        {retry()}
                    </div>
                })}
            </div>
            {move || with_sprints.get().then(|| view! { <Choices reports measure/> })}
            <div class="sheets" aria-busy=move || busy.get().to_string()>{sheets}</div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn plot(moments: &[(f64, u32)], finish: f64, until: f64) -> Plot {
        let moments = moments
            .iter()
            .map(|&(at, left)| Moment { at, left })
            .collect();
        Plot::new(moments, finish, until).unwrap()
    }

    #[test]
    fn the_axis_goes_by_whole_round_numbers() {
        for (most, expected) in [
            (0, (1, 1)),
            (1, (1, 1)),
            (4, (1, 4)),
            (5, (2, 6)),
            (11, (5, 15)),
            (24, (10, 30)),
            (41, (20, 60)),
            (120, (50, 150)),
        ] {
            assert_eq!(scale(most), expected, "up to {most}");
        }
        // Whatever arrives, it ends.
        assert!(scale(u32::MAX).1 > 0);
    }

    #[test]
    fn the_line_is_a_staircase_until_now() {
        let plot = plot(&[(0.0, 8), (25.0, 4), (50.0, 6)], 100.0, 75.0);
        assert_eq!(plot.line(), "M0 0.000H25.000V50.000H50.000V25.000H75.000");
        assert_eq!(plot.ideal_line().unwrap(), "M0 0.000L100.000 100");
        assert_eq!(plot.ideal_at(25.0), Some(6.0));
        assert_eq!((plot.left_at(24.0), plot.left_at(25.0)), (8, 4));
        assert_eq!((plot.nearest(-5.0), plot.nearest(30.0)), (0, 1));
    }

    #[test]
    fn a_late_sprint_goes_past_its_last_day() {
        let plot = plot(&[(0.0, 4)], 50.0, 200.0);
        assert_eq!(plot.ideal_line().unwrap(), "M0 0.000L25.000 100");
        assert_eq!(plot.ideal_at(100.0), Some(0.0));
        assert_eq!(plot.line(), "M0 0.000H100.000");
    }

    #[test]
    fn one_started_after_its_last_day_has_no_ideal_pace() {
        let plot = plot(&[(100.0, 4)], 50.0, 100.0);
        assert_eq!(plot.ideal_line(), None);
        assert_eq!(plot.ideal_at(100.0), None);
        assert_eq!(plot.line(), "M0 0.000H0.000");
    }

    #[test]
    fn numbers_are_said_in_their_language() {
        assert_eq!(decimal(17.5, true), "17,5");
        assert_eq!(decimal(17.5, false), "17.5");
        assert_eq!(decimal(5.0, true), "5");
        assert_eq!(decimal(10.0 / 3.0, false), "3.3");
        assert_eq!(percent(1.0, 4.0), "25.000%");
        assert_eq!(percent(0.0, 0.0), "0%");
    }
}
