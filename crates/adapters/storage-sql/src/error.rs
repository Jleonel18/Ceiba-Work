use std::fmt::Display;

use ceiba_identity::application::ports::StorageError;

/// Turns a failure of the database, or of data read from it, into the error
/// of the identity ports.
pub(crate) fn storage_error(error: impl Display) -> StorageError {
    StorageError {
        message: error.to_string(),
    }
}

/// The same, for the ports of the projects module.
pub(crate) fn project_storage_error(
    error: impl Display,
) -> ceiba_projects::application::ports::StorageError {
    ceiba_projects::application::ports::StorageError {
        message: error.to_string(),
    }
}

/// An error of the shared helpers, which speak the identity ports, for the
/// ports of the projects module.
pub(crate) fn into_project_error(
    error: StorageError,
) -> ceiba_projects::application::ports::StorageError {
    project_storage_error(error.message)
}

/// The same, for the ports of the workflow module.
pub(crate) fn workflow_storage_error(
    error: impl Display,
) -> ceiba_workflow::application::ports::StorageError {
    ceiba_workflow::application::ports::StorageError {
        message: error.to_string(),
    }
}

/// The same, for the budget of writes of the kernel (D51).
pub(crate) fn budget_error(error: impl Display) -> ceiba_kernel::BudgetError {
    ceiba_kernel::BudgetError {
        message: error.to_string(),
    }
}

/// The same, for the event inbox of the kernel (D29).
pub(crate) fn delivery_error(error: impl Display) -> ceiba_kernel::DeliveryError {
    ceiba_kernel::DeliveryError {
        message: error.to_string(),
    }
}

/// The same, for the ports of the issues module.
pub(crate) fn issue_storage_error(
    error: impl Display,
) -> ceiba_issues::application::ports::StorageError {
    ceiba_issues::application::ports::StorageError {
        message: error.to_string(),
    }
}

/// The same, for the ports of the planning module.
pub(crate) fn planning_storage_error(
    error: impl Display,
) -> ceiba_planning::application::ports::StorageError {
    ceiba_planning::application::ports::StorageError {
        message: error.to_string(),
    }
}

/// The same, for the ports of the search module.
pub(crate) fn search_storage_error(
    error: impl Display,
) -> ceiba_search::application::ports::StorageError {
    ceiba_search::application::ports::StorageError {
        message: error.to_string(),
    }
}

/// The same, for the ports of the insights module.
pub(crate) fn insights_storage_error(
    error: impl Display,
) -> ceiba_insights::application::ports::StorageError {
    ceiba_insights::application::ports::StorageError {
        message: error.to_string(),
    }
}

/// The same, for the ports of the plugins module.
pub(crate) fn plugin_storage_error(
    error: impl Display,
) -> ceiba_plugins::application::ports::StorageError {
    ceiba_plugins::application::ports::StorageError {
        message: error.to_string(),
    }
}

/// The same, for the ports of the AI plugin.
pub(crate) fn ai_storage_error(error: impl ToString) -> ceiba_ai::application::ports::StorageError {
    ceiba_ai::application::ports::StorageError {
        message: error.to_string(),
    }
}

/// The same, for the ports of the email plugin.
pub(crate) fn email_storage_error(
    error: impl Display,
) -> ceiba_email::application::ports::StorageError {
    ceiba_email::application::ports::StorageError {
        message: error.to_string(),
    }
}

/// The same, for the ports of the GitHub plugin.
pub(crate) fn github_storage_error(
    error: impl Display,
) -> ceiba_github::application::ports::StorageError {
    ceiba_github::application::ports::StorageError {
        message: error.to_string(),
    }
}

/// The same, for the ports of the notifications plugin.
pub(crate) fn notification_storage_error(
    error: impl Display,
) -> ceiba_notifications::application::ports::StorageError {
    ceiba_notifications::application::ports::StorageError {
        message: error.to_string(),
    }
}
