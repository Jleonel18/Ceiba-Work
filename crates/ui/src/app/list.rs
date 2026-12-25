//! The list of a project (E8-1 to E8-3): searching with a query, its
//! columns and the saved filters.

use super::{App, Command};
use crate::app::Ticket;
use crate::gateway::{Column, GatewayError, SavedFilter, SearchResult};

impl App {
    pub(super) fn type_query(&mut self, _query: String) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn submit_query(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn choose_example(&mut self, _query: String) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn retry_search(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn searched(
        &mut self,
        _ticket: Ticket,
        _answer: Result<SearchResult, GatewayError>,
    ) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn show_more_rows(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn choose_columns(&mut self, _open: bool) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn toggle_list_column(&mut self, _column: Column) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn move_list_column(&mut self, _column: Column, _down: bool) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn load_filters(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn filters_loaded(
        &mut self,
        _ticket: Ticket,
        _answer: Result<Vec<SavedFilter>, GatewayError>,
    ) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn choose_saved_filter(&mut self, _id: &str) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn open_new_filter(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn open_edit_filter(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn type_filter_name(&mut self, _name: String) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn toggle_filter_shared(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn submit_filter_form(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn close_filter_form(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn save_filter_changes(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn ask_to_delete_filter(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn delete_filter(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn cancel_filter_deletion(&mut self) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn filter_saved(
        &mut self,
        _ticket: Ticket,
        _answer: Result<SavedFilter, GatewayError>,
    ) -> Vec<Command> {
        Vec::new()
    }

    pub(super) fn filter_deleted(
        &mut self,
        _ticket: Ticket,
        _answer: Result<(), GatewayError>,
    ) -> Vec<Command> {
        Vec::new()
    }
}
