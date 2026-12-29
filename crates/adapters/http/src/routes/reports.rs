//! How a project is going (E10-1, D97).

use axum::Json;
use axum::extract::{RawQuery, State};
use axum::http::HeaderName;
use ceiba_insights::application::ViewReports;
use ceiba_insights::domain::{Burndown, Distribution, Reports, SprintId, SprintVelocity, Work};
use ceiba_kernel::Id;
use serde::Serialize;

use super::activity::{group, issue_type};
use crate::error::ApiError;
use crate::json::PathParams;
use crate::ports::InsightsPorts;
use crate::session::{self, Actor};
use crate::state::AppState;
use crate::wire;

#[derive(Serialize)]
struct WorkResponse {
    issues: u32,
    points: u32,
}

impl From<Work> for WorkResponse {
    fn from(work: Work) -> Self {
        Self {
            issues: work.issues,
            points: work.points,
        }
    }
}

#[derive(Serialize)]
struct SprintResponse {
    sprint_id: String,
    name: String,
}

/// What was left from that moment on.
#[derive(Serialize)]
struct StepResponse {
    at: String,
    #[serde(flatten)]
    left: WorkResponse,
}

#[derive(Serialize)]
struct BurndownResponse {
    #[serde(flatten)]
    sprint: SprintResponse,
    end_date: String,
    closed_at: Option<String>,
    steps: Vec<StepResponse>,
}

impl From<Burndown> for BurndownResponse {
    fn from(burndown: Burndown) -> Self {
        Self {
            sprint: SprintResponse {
                sprint_id: wire::id(burndown.sprint.as_id()),
                name: burndown.name,
            },
            end_date: burndown.end,
            closed_at: burndown.closed_at.map(wire::instant),
            steps: burndown
                .steps
                .into_iter()
                .map(|step| StepResponse {
                    at: wire::instant(step.at),
                    left: step.left.into(),
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct VelocityResponse {
    #[serde(flatten)]
    sprint: SprintResponse,
    committed: WorkResponse,
    completed: WorkResponse,
}

impl From<SprintVelocity> for VelocityResponse {
    fn from(velocity: SprintVelocity) -> Self {
        Self {
            sprint: SprintResponse {
                sprint_id: wire::id(velocity.sprint.as_id()),
                name: velocity.name,
            },
            committed: velocity.committed.into(),
            completed: velocity.completed.into(),
        }
    }
}

#[derive(Serialize)]
struct StatusShareResponse {
    status_id: String,
    name: String,
    category: &'static str,
    issues: u32,
}

#[derive(Serialize)]
struct AssigneeShareResponse {
    /// `null` for the ones of nobody.
    account_id: Option<String>,
    open: u32,
    done: u32,
}

#[derive(Serialize)]
struct TypeShareResponse {
    r#type: &'static str,
    open: u32,
    done: u32,
}

#[derive(Serialize)]
struct DistributionResponse {
    by_status: Vec<StatusShareResponse>,
    by_assignee: Vec<AssigneeShareResponse>,
    by_type: Vec<TypeShareResponse>,
}

impl From<Distribution> for DistributionResponse {
    fn from(distribution: Distribution) -> Self {
        Self {
            by_status: distribution
                .by_status
                .into_iter()
                .map(|share| StatusShareResponse {
                    status_id: wire::id(share.status.as_id()),
                    name: share.name,
                    category: group(share.group),
                    issues: share.issues,
                })
                .collect(),
            by_assignee: distribution
                .by_assignee
                .into_iter()
                .map(|(account, progress)| AssigneeShareResponse {
                    account_id: account.map(|account| wire::id(account.as_id())),
                    open: progress.open,
                    done: progress.done,
                })
                .collect(),
            by_type: distribution
                .by_type
                .into_iter()
                .map(|(which, progress)| TypeShareResponse {
                    r#type: issue_type(which),
                    open: progress.open,
                    done: progress.done,
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct ReportsResponse {
    /// The ones that have started, the last one first.
    sprints: Vec<SprintResponse>,
    burndown: Option<BurndownResponse>,
    velocity: Vec<VelocityResponse>,
    distribution: DistributionResponse,
}

impl From<Reports> for ReportsResponse {
    fn from(reports: Reports) -> Self {
        Self {
            sprints: reports
                .sprints
                .into_iter()
                .map(|sprint| SprintResponse {
                    sprint_id: wire::id(sprint.id.as_id()),
                    name: sprint.name,
                })
                .collect(),
            burndown: reports.burndown.map(Into::into),
            velocity: reports.velocity.into_iter().map(Into::into).collect(),
            distribution: reports.distribution.into(),
        }
    }
}

/// The sprint whose burndown is asked for, if any.
fn sprint_asked(query: Option<&str>) -> Result<Option<SprintId>, ApiError> {
    query
        .unwrap_or_default()
        .split('&')
        .find_map(|pair| pair.strip_prefix("sprint="))
        .map(|sprint| {
            sprint
                .parse::<Id>()
                .map(SprintId::new)
                .map_err(|_| ApiError::malformed_request())
        })
        .transpose()
}

/// `GET /organizations/{org}/projects/{project}/reports?sprint=`.
pub(crate) async fn show<P: InsightsPorts>(
    State(state): State<AppState<P>>,
    actor: Actor,
    PathParams((organization, project)): PathParams<(String, String)>,
    RawQuery(query): RawQuery,
) -> Result<([(HeaderName, String); 1], Json<ReportsResponse>), ApiError> {
    let (actor, organization, project) =
        wire::insights_place(&organization, &project, actor.account_id)?;
    let sprint = sprint_asked(query.as_deref())?;
    let ports = &*state.ports;
    let reports = ViewReports::new(ports.project_log(), ports.insights_access())
        .execute(actor, organization, project, sprint)
        .await?;
    Ok(([session::no_store()], Json(reports.into())))
}
