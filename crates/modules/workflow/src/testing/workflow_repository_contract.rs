//! The contract of [`WorkflowRepository`]: what every adapter of the port
//! must honour. The in-memory adapter runs it in this crate; the SQL
//! adapters run the same cases in theirs, on SQLite and PostgreSQL.
//!
//! The workflow tables refer to projects, organizations and accounts only
//! by their identifiers, without foreign keys to other modules (D37), so
//! the cases need nothing else stored. `stored_event_ids` reads which
//! events the adapter stored.

use ceiba_kernel::{Id, Language, Timestamp};

use crate::application::ports::{SaveNewOutcome, SaveOutcome, WorkflowRepository};
use crate::domain::{
    AccountId, BoardMode, Change, ColumnLayout, OrganizationId, ProjectId, StatusCategory,
    StatusId, WipLimit, Workflow, WorkflowTemplate,
};

fn now() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-20T10:00:00.123Z").unwrap()
}

fn later() -> Timestamp {
    Timestamp::parse_rfc3339("2026-11-21T08:30:00Z").unwrap()
}

fn new_id() -> Id {
    Id::new_v7(now())
}

fn change() -> Change {
    Change {
        event_id: new_id(),
        actor: AccountId::new(new_id()),
        now: later(),
    }
}

fn scrum(language: Language) -> (Workflow, crate::domain::WorkflowEvent) {
    Workflow::from_template(
        ProjectId::new(new_id()),
        OrganizationId::new(new_id()),
        WorkflowTemplate::Scrum,
        language,
        new_id,
        new_id(),
        AccountId::new(new_id()),
        now(),
    )
}

pub async fn an_unknown_project_has_no_workflow<R: WorkflowRepository>(repository: &R) {
    let found = repository.find(ProjectId::new(new_id())).await.unwrap();
    assert_eq!(found, None);
}

pub async fn a_new_workflow_is_found_as_it_was_saved<R: WorkflowRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (workflow, event) = scrum(Language::English);
    let outcome = repository
        .save_new(&workflow, std::slice::from_ref(&event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveNewOutcome::Saved);
    let found = repository.find(workflow.project_id()).await.unwrap();
    assert_eq!(found, Some(workflow));
    assert!(stored_event_ids().await.contains(&event.id()));
}

pub async fn a_project_gets_only_one_workflow<R: WorkflowRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (workflow, event) = scrum(Language::Spanish);
    repository
        .save_new(&workflow, std::slice::from_ref(&event))
        .await
        .unwrap();
    let (again, again_event) = Workflow::from_template(
        workflow.project_id(),
        workflow.organization_id(),
        WorkflowTemplate::Scrum,
        Language::English,
        new_id,
        new_id(),
        AccountId::new(new_id()),
        later(),
    );
    let outcome = repository
        .save_new(&again, std::slice::from_ref(&again_event))
        .await
        .unwrap();
    assert_eq!(outcome, SaveNewOutcome::AlreadyExists);
    let found = repository.find(workflow.project_id()).await.unwrap();
    assert_eq!(found, Some(workflow));
    assert!(!stored_event_ids().await.contains(&again_event.id()));
}

pub async fn a_change_is_saved_with_its_event<R: WorkflowRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (mut workflow, created) = scrum(Language::Spanish);
    repository
        .save_new(&workflow, std::slice::from_ref(&created))
        .await
        .unwrap();
    let added = workflow
        .add_status(
            StatusId::new(new_id()),
            "En revisión",
            StatusCategory::InProgress,
            change(),
        )
        .unwrap();
    let outcome = repository
        .save(&workflow, std::slice::from_ref(&added))
        .await
        .unwrap();
    assert_eq!(outcome, SaveOutcome::Saved);
    assert_eq!(
        repository.find(workflow.project_id()).await.unwrap(),
        Some(workflow)
    );
    assert!(stored_event_ids().await.contains(&added.id()));
}

pub async fn the_order_and_the_default_done_status_are_kept<R: WorkflowRepository>(repository: &R) {
    let (mut workflow, created) = scrum(Language::Spanish);
    repository
        .save_new(&workflow, std::slice::from_ref(&created))
        .await
        .unwrap();
    let released = StatusId::new(new_id());
    let added = workflow
        .add_status(released, "Publicado", StatusCategory::Done, change())
        .unwrap();
    repository
        .save(&workflow, std::slice::from_ref(&added))
        .await
        .unwrap();
    let mut order: Vec<StatusId> = workflow.statuses().iter().map(|s| s.id()).collect();
    order.reverse();
    let reordered = workflow.reorder(&order, change()).unwrap();
    repository
        .save(&workflow, std::slice::from_ref(&reordered))
        .await
        .unwrap();
    let chosen = workflow.set_default_done(released, change()).unwrap();
    repository
        .save(&workflow, std::slice::from_ref(&chosen))
        .await
        .unwrap();
    let to_do = workflow.statuses().last().unwrap().id();
    let regrouped = workflow
        .rename_status(to_do, "Pendiente", change())
        .unwrap();
    repository
        .save(&workflow, std::slice::from_ref(&regrouped))
        .await
        .unwrap();
    // Removing a status: first it is stored as retiring, with its mark
    // (D42), then it leaves the workflow.
    let removed_id = workflow.statuses()[1].id();
    let retiring = workflow.begin_removal(removed_id, change()).unwrap();
    repository
        .save(&workflow, std::slice::from_ref(&retiring))
        .await
        .unwrap();
    let found = repository
        .find(workflow.project_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found, workflow);
    let mark = found.status(removed_id).unwrap().retiring().unwrap();
    assert_eq!(mark.revision(), 6);
    let removed = workflow
        .complete_removal(removed_id, mark, change())
        .unwrap();
    repository
        .save(&workflow, std::slice::from_ref(&removed))
        .await
        .unwrap();

    let found = repository
        .find(workflow.project_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found, workflow);
    assert_eq!(found.default_done(), released);
    assert_eq!(found.revision(), 7);
}

/// The columns come back with their names, also after moving them, and
/// after one is left with a single status (E5-5).
pub async fn the_columns_of_the_board_are_kept<R: WorkflowRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (mut workflow, created) = scrum(Language::Spanish);
    repository
        .save_new(&workflow, std::slice::from_ref(&created))
        .await
        .unwrap();
    let review = StatusId::new(new_id());
    let added = workflow
        .add_status(review, "En revisión", StatusCategory::InProgress, change())
        .unwrap();
    repository
        .save(&workflow, std::slice::from_ref(&added))
        .await
        .unwrap();
    let ids: Vec<StatusId> = workflow.statuses().iter().map(|s| s.id()).collect();
    let configured = workflow
        .configure_columns(
            &[
                ColumnLayout {
                    name: None,
                    statuses: vec![ids[2]],
                    wip_limit: Some(999),
                },
                ColumnLayout {
                    name: Some("Desarrollo".to_owned()),
                    statuses: vec![ids[3], ids[1]],
                    wip_limit: Some(1),
                },
                ColumnLayout {
                    name: None,
                    statuses: vec![ids[0]],
                    wip_limit: None,
                },
            ],
            change(),
        )
        .unwrap();
    repository
        .save(&workflow, std::slice::from_ref(&configured))
        .await
        .unwrap();
    assert_eq!(
        repository.find(workflow.project_id()).await.unwrap(),
        Some(workflow.clone())
    );
    assert!(stored_event_ids().await.contains(&configured.id()));

    let retiring = workflow.begin_removal(review, change()).unwrap();
    repository
        .save(&workflow, std::slice::from_ref(&retiring))
        .await
        .unwrap();
    let mark = workflow.status(review).unwrap().retiring().unwrap();
    let removed = workflow.complete_removal(review, mark, change()).unwrap();
    repository
        .save(&workflow, std::slice::from_ref(&removed))
        .await
        .unwrap();
    let found = repository
        .find(workflow.project_id())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found, workflow);
    assert_eq!(found.column_runs().len(), 3);
    assert!(
        found
            .column_runs()
            .iter()
            .all(|column| column.name.is_none())
    );
    // Each limit stays with its column (E5-2).
    let limits: Vec<Option<u32>> = found
        .column_runs()
        .iter()
        .map(|column| column.wip_limit.map(WipLimit::get))
        .collect();
    assert_eq!(limits, [Some(999), Some(1), None]);
}

/// The mode of the board is stored both ways, with its event (E5-3, D100).
pub async fn the_mode_of_the_board_is_kept<R: WorkflowRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (mut workflow, created) = scrum(Language::Spanish);
    repository
        .save_new(&workflow, std::slice::from_ref(&created))
        .await
        .unwrap();
    for mode in [BoardMode::Kanban, BoardMode::Sprint] {
        let changed = workflow.set_board_mode(mode, change()).unwrap();
        let outcome = repository
            .save(&workflow, std::slice::from_ref(&changed))
            .await
            .unwrap();
        assert_eq!(outcome, SaveOutcome::Saved);
        let found = repository.find(workflow.project_id()).await.unwrap();
        assert_eq!(found.as_ref(), Some(&workflow));
        assert!(stored_event_ids().await.contains(&changed.id()));
    }
}

pub async fn a_save_from_a_stale_copy_stores_nothing<R: WorkflowRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (workflow, created) = scrum(Language::Spanish);
    repository
        .save_new(&workflow, std::slice::from_ref(&created))
        .await
        .unwrap();
    let mut first = workflow.clone();
    let mut second = workflow.clone();
    let first_event = first
        .add_status(
            StatusId::new(new_id()),
            "Uno",
            StatusCategory::InProgress,
            change(),
        )
        .unwrap();
    let second_event = second
        .add_status(
            StatusId::new(new_id()),
            "Dos",
            StatusCategory::InProgress,
            change(),
        )
        .unwrap();
    let saved = repository
        .save(&first, std::slice::from_ref(&first_event))
        .await
        .unwrap();
    let stale = repository
        .save(&second, std::slice::from_ref(&second_event))
        .await
        .unwrap();
    assert_eq!(saved, SaveOutcome::Saved);
    assert_eq!(stale, SaveOutcome::Stale);
    assert_eq!(
        repository.find(workflow.project_id()).await.unwrap(),
        Some(first)
    );
    assert!(!stored_event_ids().await.contains(&second_event.id()));
}

pub async fn of_two_saves_at_the_same_time_only_one_is_stored<R: WorkflowRepository>(
    repository: &R,
    stored_event_ids: impl AsyncFn() -> Vec<Id>,
) {
    let (workflow, created) = scrum(Language::Spanish);
    repository
        .save_new(&workflow, std::slice::from_ref(&created))
        .await
        .unwrap();
    let mut first = workflow.clone();
    let mut second = workflow.clone();
    let first_event = first
        .add_status(
            StatusId::new(new_id()),
            "Uno",
            StatusCategory::InProgress,
            change(),
        )
        .unwrap();
    let second_event = second
        .add_status(
            StatusId::new(new_id()),
            "Dos",
            StatusCategory::InProgress,
            change(),
        )
        .unwrap();
    let (one, other) = futures::join!(
        repository.save(&first, std::slice::from_ref(&first_event)),
        repository.save(&second, std::slice::from_ref(&second_event)),
    );
    let (one, other) = (one.unwrap(), other.unwrap());
    let mut outcomes = [one, other];
    outcomes.sort_by_key(|outcome| *outcome == SaveOutcome::Stale);
    assert_eq!(outcomes, [SaveOutcome::Saved, SaveOutcome::Stale]);

    // What is stored is the change that was saved, with its event, and
    // nothing of the one that was not.
    let (saved, saved_event, lost_event) = if one == SaveOutcome::Saved {
        (first, first_event, second_event)
    } else {
        (second, second_event, first_event)
    };
    assert_eq!(
        repository.find(workflow.project_id()).await.unwrap(),
        Some(saved)
    );
    let stored = stored_event_ids().await;
    assert!(stored.contains(&saved_event.id()));
    assert!(!stored.contains(&lost_event.id()));
}
