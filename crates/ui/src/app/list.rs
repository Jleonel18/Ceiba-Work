//! The list of a project (E8-1 to E8-3): searching with a query, its
//! columns and the saved filters. A query is never read here: the system
//! reads it and answers which issues it finds.

use std::collections::HashSet;

use super::{App, Command, Screen, Ticket};
use crate::gateway::{
    AccountId, Column, FilterDraft, GatewayError, IssueId, ProjectId, SavedFilter, SearchResult,
};
use crate::screens::account::Loadable;
use crate::screens::list::{
    FilterForm, FilterFormError, FilterNotice, ListTab, PAGE_ROWS, QueryError, Running,
    SearchNotice, Writing,
};
use crate::screens::project::{ProjectPage, ProjectTab, ProjectView};

impl App {
    fn list_mut(&mut self) -> Option<&mut ListTab> {
        self.project_page_mut().map(|page| &mut page.list)
    }

    /// What the list needs besides the board: the names of the people, the
    /// saved filters and a fresh result of the query it shows.
    pub(super) fn open_list(&mut self) -> Vec<Command> {
        let mut commands = Vec::new();
        if self.project_page_mut().is_some_and(|page| {
            !matches!(page.members, Loadable::Loaded(_)) && page.loading.is_none()
        }) {
            commands.extend(self.load_project_members());
        }
        // The search below answers for the issues as they are now.
        if let Some(list) = self.list_mut() {
            list.seen = None;
        }
        commands.extend(self.load_filters());
        commands.extend(self.search_again());
        commands
    }

    /// The queries are written in the language of the interface: they are
    /// asked for again in the new one.
    pub(super) fn rewrite_list(&mut self) -> Vec<Command> {
        if self
            .project_page_mut()
            .is_none_or(|page| page.tab != ProjectTab::List)
        {
            return Vec::new();
        }
        let mut commands = self.load_filters();
        commands.extend(self.search_again());
        commands
    }

    // Searching

    /// Sends `query`: the answer of any older search no longer counts.
    fn send_search(&mut self, query: String, field: Option<String>) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let language = self.language;
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        page.list.running = Some(Running {
            ticket,
            query: query.clone(),
            field,
        });
        vec![Command::Search(
            ticket,
            organization,
            project,
            query,
            language,
        )]
    }

    /// Runs the query shown again, or the one on its way, without touching
    /// what the person has typed since.
    fn search_again(&mut self) -> Vec<Command> {
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        let (query, field) = match &list.running {
            Some(running) => (running.query.clone(), running.field.clone()),
            None => (
                list.current.clone(),
                (list.typed == list.current).then(|| list.typed.clone()),
            ),
        };
        self.send_search(query, field)
    }

    pub(super) fn type_query(&mut self, query: String) -> Vec<Command> {
        if let Some(list) = self.list_mut() {
            list.typed = query;
        }
        Vec::new()
    }

    /// Runs what is in the field, as the person asked: from the first rows.
    pub(super) fn submit_query(&mut self) -> Vec<Command> {
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        list.notice = None;
        list.rows = PAGE_ROWS;
        list.asked.clear();
        let typed = list.typed.clone();
        self.send_search(typed.clone(), Some(typed))
    }

    pub(super) fn choose_example(&mut self, query: String) -> Vec<Command> {
        self.type_query(query);
        self.submit_query()
    }

    pub(super) fn retry_search(&mut self) -> Vec<Command> {
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        if list.notice != Some(SearchNotice::Unreachable) {
            return Vec::new();
        }
        list.notice = None;
        let query = list.notice_query.clone();
        let field = (list.typed == query).then(|| query.clone());
        self.send_search(query, field)
    }

    pub(super) fn searched(
        &mut self,
        ticket: Ticket,
        answer: Result<SearchResult, GatewayError>,
    ) -> Vec<Command> {
        if self
            .list_mut()
            .is_none_or(|list| list.running.as_ref().map(|running| running.ticket) != Some(ticket))
        {
            return Vec::new();
        }
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        let Some(running) = list.running.take() else {
            return Vec::new();
        };
        let error = match answer {
            Ok(found) => {
                if running.query == list.current {
                    list.bulk.keep_only(&found.issue_ids.iter().collect());
                } else {
                    list.bulk.start_over();
                }
                if running.field.as_ref() == Some(&list.typed) {
                    list.typed = found.query.clone();
                }
                if list.notice_query == running.query {
                    list.notice = None;
                }
                list.current = found.query;
                list.result = Some(found.issue_ids);
                list.unchecked = true;
                return Vec::new();
            }
            Err(error) => error,
        };
        match error.code() {
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                return Vec::new();
            }
            Some("not_allowed") => return self.refresh_project(),
            _ => {}
        }
        list.notice = Some(match (QueryError::of(&error), error.code()) {
            (Some(wrong), _) => SearchNotice::Query(wrong),
            (None, None) => SearchNotice::Unreachable,
            (None, Some(_)) => SearchNotice::Failed(error.failure()),
        });
        list.notice_query = running.query;
        Vec::new()
    }

    /// After every message: keeps the result of the list in step with the
    /// issues of the page. A change of them runs the query again; an issue
    /// found that the page does not have makes it read them, once for each.
    pub(super) fn follow_list(&mut self) -> Vec<Command> {
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        if page.tab != ProjectTab::List || page.board.issues_loading.is_some() {
            return Vec::new();
        }
        let Loadable::Loaded(issues) = &page.board.issues else {
            return Vec::new();
        };
        let list = &mut page.list;
        let same = list.seen.as_ref().is_some_and(|seen| {
            seen.len() == issues.len()
                && seen.iter().zip(issues).all(|((id, revision, rank), now)| {
                    *id == now.id && *revision == now.revision && *rank == now.rank
                })
        });
        if !same {
            list.bulk
                .keep_only(&issues.iter().map(|issue| &issue.id).collect());
            let now = issues
                .iter()
                .map(|issue| (issue.id.clone(), issue.revision, issue.rank.clone()))
                .collect();
            if list.seen.replace(now).is_some() {
                return self.search_again();
            }
        }
        if !list.unchecked || list.running.is_some() {
            return Vec::new();
        }
        list.unchecked = false;
        let known: HashSet<&IssueId> = issues.iter().map(|issue| &issue.id).collect();
        let missing: Vec<IssueId> = list
            .result
            .iter()
            .flatten()
            .filter(|id| !known.contains(id) && !list.asked.contains(id))
            .cloned()
            .collect();
        if missing.is_empty() {
            return Vec::new();
        }
        list.asked.extend(missing);
        self.load_issues()
    }

    // Rows and columns

    pub(super) fn show_more_rows(&mut self) -> Vec<Command> {
        if let Some(list) = self.list_mut()
            && list.has_more()
        {
            list.rows += PAGE_ROWS;
        }
        Vec::new()
    }

    pub(super) fn choose_columns(&mut self, open: bool) -> Vec<Command> {
        if let Some(list) = self.list_mut() {
            list.choosing_columns = open;
        }
        Vec::new()
    }

    /// Shows or hides a column; one is always left.
    pub(super) fn toggle_list_column(&mut self, column: Column) -> Vec<Command> {
        if let Some(list) = self.list_mut() {
            if !list.columns.contains(&column) {
                list.columns.push(column);
            } else if list.columns.len() > 1 {
                list.columns.retain(|shown| *shown != column);
            }
        }
        Vec::new()
    }

    pub(super) fn move_list_column(&mut self, column: Column, down: bool) -> Vec<Command> {
        if let Some(list) = self.list_mut()
            && let Some(from) = list.columns.iter().position(|shown| *shown == column)
        {
            let to = if down {
                Some(from + 1).filter(|to| *to < list.columns.len())
            } else {
                from.checked_sub(1)
            };
            if let Some(to) = to {
                list.columns.swap(from, to);
            }
        }
        Vec::new()
    }

    // Saved filters

    pub(super) fn load_filters(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let language = self.language;
        let Some(page) = self.project_page_mut() else {
            return Vec::new();
        };
        let project = page.project.id.clone();
        page.list.filters_loading = Some(ticket);
        if page.list.filters == Loadable::Failed {
            page.list.filters = Loadable::Loading;
        }
        vec![Command::LoadFilters(
            ticket,
            organization,
            project,
            language,
        )]
    }

    pub(super) fn filters_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Vec<SavedFilter>, GatewayError>,
    ) -> Vec<Command> {
        if self
            .list_mut()
            .is_none_or(|list| list.filters_loading != Some(ticket))
        {
            return Vec::new();
        }
        if let Err(error) = &answer {
            if self.ended(ticket, error) {
                return Vec::new();
            }
            if error.code() == Some("project_not_found") {
                self.screen = Screen::Project(ProjectView::NotFound);
                return Vec::new();
            }
        }
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        list.filters_loading = None;
        match answer {
            Ok(filters) => {
                list.filters = Loadable::Loaded(filters);
                close_dialog_of_gone(list);
            }
            // Filters already shown stay.
            Err(error) => {
                if !matches!(list.filters, Loadable::Loaded(_)) {
                    list.filters = Loadable::Failed;
                }
                if error.code() == Some("not_allowed") {
                    return self.refresh_project();
                }
            }
        }
        Vec::new()
    }

    /// Puts the query and the columns of a filter and runs it.
    pub(super) fn choose_saved_filter(&mut self, id: &str) -> Vec<Command> {
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        let Some(filter) = list.filter(id).cloned() else {
            return Vec::new();
        };
        list.chosen = Some(filter.id);
        list.columns = filter.columns;
        list.typed = filter.query;
        list.filter_notice = None;
        self.submit_query()
    }

    /// The page, while nothing of the filters is open or on its way.
    fn page_for_filters(&mut self) -> Option<&mut ProjectPage> {
        self.project_page_mut().filter(|page| {
            page.list.form.is_none()
                && page.list.removing.is_none()
                && page.list.writing.is_none()
                && page.list.filters.loaded().is_some()
        })
    }

    fn account(&self) -> Option<AccountId> {
        self.session
            .as_ref()
            .map(|session| session.account_id.clone())
    }

    pub(super) fn open_new_filter(&mut self) -> Vec<Command> {
        if let Some(page) = self.page_for_filters() {
            page.list.filter_notice = None;
            page.list.form = Some(FilterForm {
                editing: None,
                name: String::new(),
                shared: false,
                error: None,
            });
        }
        Vec::new()
    }

    pub(super) fn open_edit_filter(&mut self) -> Vec<Command> {
        let Some(account) = self.account() else {
            return Vec::new();
        };
        if let Some(page) = self.page_for_filters()
            && page.list.owns_chosen(&account)
            && let Some(filter) = page.list.chosen()
        {
            let form = FilterForm {
                editing: Some(filter.id.clone()),
                name: filter.name.clone(),
                shared: filter.shared,
                error: None,
            };
            page.list.filter_notice = None;
            page.list.form = Some(form);
        }
        Vec::new()
    }

    /// The dialog of a filter, while nothing of it is on its way.
    fn filter_form(&mut self) -> Option<(bool, &mut FilterForm)> {
        let page = self
            .project_page_mut()
            .filter(|page| page.list.writing.is_none())?;
        let writes = page.writes();
        page.list.form.as_mut().map(|form| (writes, form))
    }

    pub(super) fn type_filter_name(&mut self, name: String) -> Vec<Command> {
        if let Some((_, form)) = self.filter_form() {
            form.name = name;
            form.error = None;
        }
        Vec::new()
    }

    /// Sharing is for whoever writes; a shared one may always be made
    /// private.
    pub(super) fn toggle_filter_shared(&mut self) -> Vec<Command> {
        if let Some((writes, form)) = self.filter_form()
            && (writes || form.shared)
        {
            form.shared = !form.shared;
            form.error = None;
        }
        Vec::new()
    }

    pub(super) fn submit_filter_form(&mut self) -> Vec<Command> {
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        if list.writing.is_some() {
            return Vec::new();
        }
        let Some(form) = list.form.as_mut() else {
            return Vec::new();
        };
        form.error = None;
        let (name, shared, editing) = (form.name.clone(), form.shared, form.editing.clone());
        match editing {
            None => {
                let draft = FilterDraft {
                    name,
                    query: list.typed.clone(),
                    columns: list.columns.clone(),
                    shared,
                };
                let field = Some(list.typed.clone());
                self.write_filter(None, draft, field)
            }
            // Renaming or sharing keeps the query and columns it has.
            Some(id) => {
                let Some(filter) = list.filter(&id) else {
                    return Vec::new();
                };
                let draft = FilterDraft {
                    name,
                    query: filter.query.clone(),
                    columns: filter.columns.clone(),
                    shared,
                };
                let revision = filter.revision;
                self.write_filter(Some((id, revision)), draft, None)
            }
        }
    }

    pub(super) fn save_filter_changes(&mut self) -> Vec<Command> {
        let Some(account) = self.account() else {
            return Vec::new();
        };
        let Some(page) = self.page_for_filters() else {
            return Vec::new();
        };
        let list = &mut page.list;
        if !list.owns_chosen(&account) || !list.differs_from_chosen() {
            return Vec::new();
        }
        let Some(filter) = list.chosen() else {
            return Vec::new();
        };
        let draft = FilterDraft {
            name: filter.name.clone(),
            query: list.typed.clone(),
            columns: list.columns.clone(),
            shared: filter.shared,
        };
        let over = (filter.id.clone(), filter.revision);
        let field = Some(list.typed.clone());
        list.filter_notice = None;
        self.write_filter(Some(over), draft, field)
    }

    /// Sends a filter once: a new one, or over a filter and its revision.
    fn write_filter(
        &mut self,
        over: Option<(String, u64)>,
        draft: FilterDraft,
        field: Option<String>,
    ) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let language = self.language;
        let Some((project, list)) = self.project_and_list() else {
            return Vec::new();
        };
        list.writing = Some(Writing {
            ticket,
            filter: over.as_ref().map(|(id, _)| id.clone()),
            field,
        });
        vec![match over {
            Some((id, revision)) => {
                Command::EditFilter(ticket, organization, project, id, revision, draft, language)
            }
            None => Command::SaveFilter(ticket, organization, project, draft, language),
        }]
    }

    fn project_and_list(&mut self) -> Option<(ProjectId, &mut ListTab)> {
        self.project_page_mut()
            .map(|page| (page.project.id.clone(), &mut page.list))
    }

    pub(super) fn close_filter_form(&mut self) -> Vec<Command> {
        if let Some(list) = self.list_mut()
            && list.writing.is_none()
        {
            list.form = None;
        }
        Vec::new()
    }

    pub(super) fn ask_to_delete_filter(&mut self) -> Vec<Command> {
        let Some(account) = self.account() else {
            return Vec::new();
        };
        if let Some(page) = self.page_for_filters() {
            let configures = page.configures();
            if page.list.may_delete_chosen(&account, configures) {
                page.list.filter_notice = None;
                page.list.removing = page.list.chosen.clone();
            }
        }
        Vec::new()
    }

    pub(super) fn cancel_filter_deletion(&mut self) -> Vec<Command> {
        if let Some(list) = self.list_mut()
            && list.writing.is_none()
        {
            list.removing = None;
        }
        Vec::new()
    }

    pub(super) fn delete_filter(&mut self) -> Vec<Command> {
        let Some(organization) = self.organization() else {
            return Vec::new();
        };
        let ticket = self.ticket();
        let Some((project, list)) = self.project_and_list() else {
            return Vec::new();
        };
        if list.writing.is_some() {
            return Vec::new();
        }
        let Some(id) = list.removing.clone() else {
            return Vec::new();
        };
        list.writing = Some(Writing {
            ticket,
            filter: Some(id.clone()),
            field: None,
        });
        vec![Command::DeleteFilter(ticket, organization, project, id)]
    }

    /// The write that `ticket` sent from the page open, no longer on its way.
    fn written(&mut self, ticket: Ticket) -> Option<Writing> {
        self.list_mut()?
            .writing
            .take_if(|writing| writing.ticket == ticket)
    }

    pub(super) fn filter_saved(
        &mut self,
        ticket: Ticket,
        answer: Result<SavedFilter, GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        // Sent from a page that is gone: a new one reads its filters.
        let Some(writing) = self.written(ticket) else {
            return Vec::new();
        };
        let error = match answer {
            Ok(saved) => return self.take_saved_filter(saved, writing.field),
            Err(error) => error,
        };
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        // It may have been saved: never sent again by itself.
        if error.outcome_unknown() {
            list.form = None;
            list.filter_notice = Some(match error {
                GatewayError::Unreachable => FilterNotice::Unreachable,
                GatewayError::Code { .. } => FilterNotice::Failed(error.failure()),
            });
            return self.load_filters();
        }
        match error.code() {
            Some("changed_meanwhile") => {
                match list.form.as_mut() {
                    Some(form) => form.error = Some(FilterFormError::ChangedMeanwhile),
                    None => list.filter_notice = Some(FilterNotice::ChangedMeanwhile),
                }
                return self.load_filters();
            }
            Some("filter_not_found") => return self.filter_is_gone(writing.filter),
            Some("not_allowed") => {
                list.form = None;
                let mut commands = self.refresh_project();
                commands.extend(self.load_filters());
                return commands;
            }
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                return Vec::new();
            }
            _ => {}
        }
        let wrong = FilterFormError::of(&error);
        match (list.form.as_mut(), wrong) {
            (Some(form), Some(wrong)) => form.error = Some(wrong),
            // Without a dialog, the query saved over a filter was wrong.
            (None, Some(FilterFormError::Query(wrong))) => {
                list.notice = Some(SearchNotice::Query(wrong));
                list.notice_query = writing.field.unwrap_or_default();
            }
            (None, Some(FilterFormError::TooMany)) => {
                list.filter_notice = Some(FilterNotice::TooMany);
            }
            _ => {
                list.form = None;
                list.filter_notice = Some(FilterNotice::Failed(error.failure()));
            }
        }
        Vec::new()
    }

    /// The filter as it was stored is the one chosen; if its query is what
    /// was typed, it runs.
    fn take_saved_filter(&mut self, saved: SavedFilter, field: Option<String>) -> Vec<Command> {
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        list.form = None;
        list.filter_notice = None;
        list.chosen = Some(saved.id.clone());
        let run = field.and_then(|field| {
            let untouched = field == list.typed;
            if untouched {
                list.typed = saved.query.clone();
            }
            (saved.query != list.current).then(|| (saved.query.clone(), untouched))
        });
        if let Loadable::Loaded(filters) = &mut list.filters {
            filters.retain(|known| known.id != saved.id);
            filters.push(saved);
            filters.sort_by_key(|filter| filter.name.to_lowercase());
        }
        let mut commands = self.load_filters();
        if let Some((query, untouched)) = run {
            let field = untouched.then(|| query.clone());
            commands.extend(self.send_search(query, field));
        }
        commands
    }

    fn filter_is_gone(&mut self, id: Option<String>) -> Vec<Command> {
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        forget_filter(list, id.as_deref());
        list.form = None;
        list.filter_notice = Some(FilterNotice::Gone);
        self.load_filters()
    }

    pub(super) fn filter_deleted(
        &mut self,
        ticket: Ticket,
        answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        if let Err(error) = &answer
            && self.ended(ticket, error)
        {
            return Vec::new();
        }
        let Some(writing) = self.written(ticket) else {
            return Vec::new();
        };
        let Some(list) = self.list_mut() else {
            return Vec::new();
        };
        list.removing = None;
        let Err(error) = answer else {
            forget_filter(list, writing.filter.as_deref());
            return self.load_filters();
        };
        match error.code() {
            Some("filter_not_found") => return self.filter_is_gone(writing.filter),
            Some("project_not_found") => {
                self.screen = Screen::Project(ProjectView::NotFound);
                return Vec::new();
            }
            None => list.filter_notice = Some(FilterNotice::Unreachable),
            Some(_) => list.filter_notice = Some(FilterNotice::Failed(error.failure())),
        }
        let mut commands = self.load_filters();
        if error.code() == Some("not_allowed") {
            commands.extend(self.refresh_project());
        }
        commands
    }
}

/// Closes the dialog of a filter that is no longer on the list: nothing else
/// could be done with it, and it would keep the others from opening. What is
/// on its way says it by itself when it is answered.
fn close_dialog_of_gone(list: &mut ListTab) {
    let open = list
        .removing
        .as_ref()
        .or_else(|| list.form.as_ref()?.editing.as_ref());
    if list.writing.is_none() && open.is_some_and(|id| list.filter(id).is_none()) {
        list.removing = None;
        list.form = None;
        list.filter_notice = Some(FilterNotice::Gone);
    }
}

/// Takes a filter off the list, and out of the choice.
fn forget_filter(list: &mut ListTab, id: Option<&str>) {
    if let Loadable::Loaded(filters) = &mut list.filters {
        filters.retain(|filter| Some(filter.id.as_str()) != id);
    }
    if list.chosen.as_deref() == id {
        list.chosen = None;
    }
}
