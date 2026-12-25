//! The columns of a file: the header of each one in an export and the ones
//! an import recognizes.

use crate::domain::Language;
use crate::domain::query::folded;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Column {
    Key,
    Id,
    Type,
    Title,
    Description,
    Status,
    Group,
    Assignee,
    Reporter,
    Priority,
    Points,
    Labels,
    Sprint,
    Version,
    Parent,
    Start,
    Due,
    Created,
    Updated,
}

/// The columns of an export, in its order, with their headers.
const EXPORTED: [(Column, &str, &str); 18] = [
    (Column::Key, "Key", "Clave"),
    (Column::Type, "Type", "Tipo"),
    (Column::Title, "Title", "Título"),
    (Column::Description, "Description", "Descripción"),
    (Column::Status, "Status", "Estado"),
    (Column::Group, "Status group", "Grupo del estado"),
    (Column::Assignee, "Assignee", "Asignado"),
    (Column::Reporter, "Reporter", "Creador"),
    (Column::Priority, "Priority", "Prioridad"),
    (Column::Points, "Points", "Puntos"),
    (Column::Labels, "Labels", "Etiquetas"),
    (Column::Sprint, "Sprint", "Sprint"),
    (Column::Version, "Version", "Versión"),
    (Column::Parent, "Parent", "Padre"),
    (Column::Start, "Start date", "Fecha de inicio"),
    (Column::Due, "Due date", "Fecha de vencimiento"),
    (Column::Created, "Created", "Creada"),
    (Column::Updated, "Updated", "Actualizada"),
];

/// Other headers an import takes, those of Jira, already folded. Who created
/// an issue and when are not imported.
const OTHERS: &[(Column, &[&str])] = &[
    (Column::Key, &["issue key", "clave de incidencia"]),
    (Column::Id, &["issue id", "id de la incidencia"]),
    (Column::Type, &["issue type", "tipo de incidencia"]),
    (Column::Title, &["summary", "resumen"]),
    (Column::Group, &["status category", "categoria de estado"]),
    (Column::Assignee, &["persona asignada"]),
    (
        Column::Points,
        &[
            "story points",
            "custom field (story points)",
            "custom field (story point estimate)",
        ],
    ),
    (Column::Start, &["custom field (start date)"]),
    (
        Column::Version,
        &["fix version/s", "fix versions", "versiones corregidas"],
    ),
    (
        Column::Parent,
        &["parent id", "parent key", "custom field (epic link)"],
    ),
];

impl Column {
    /// The columns of an export with their headers in a language.
    pub(super) fn exported(language: Language) -> impl Iterator<Item = (Self, &'static str)> {
        EXPORTED
            .iter()
            .map(move |(column, english, spanish)| match language {
                Language::English => (*column, *english),
                Language::Spanish => (*column, *spanish),
            })
    }

    /// Whether every header is one of an export: a file of ours, though some
    /// columns were taken out. Jira calls the title something else.
    pub(super) fn all_exported(headers: &[String]) -> bool {
        headers
            .iter()
            .map(|header| header.trim())
            .filter(|header| !header.is_empty())
            .all(|header| {
                EXPORTED
                    .iter()
                    .any(|(_, english, spanish)| header == *english || header == *spanish)
            })
    }

    /// The column a header names, if it is one that is imported.
    pub(super) fn imported(header: &str) -> Option<Self> {
        let header = folded(header.trim());
        let own = EXPORTED
            .iter()
            .find(|(_, english, spanish)| folded(english) == header || folded(spanish) == header)
            .map(|(column, _, _)| *column);
        let column = own.or_else(|| {
            OTHERS
                .iter()
                .find(|(_, headers)| headers.contains(&header.as_str()))
                .map(|(column, _)| *column)
        })?;
        (!matches!(column, Self::Reporter | Self::Created | Self::Updated)).then_some(column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_header_of_the_design_is_recognized() {
        let headers = [
            "Summary",
            "Resumen",
            "Issue Type",
            "Tipo de incidencia",
            "Issue key",
            "Clave de incidencia",
            "Issue id",
            "ID de la incidencia",
            "Status",
            "Estado",
            "Status Category",
            "Categoría de estado",
            "Priority",
            "Prioridad",
            "Assignee",
            "Persona asignada",
            "Description",
            "Descripción",
            "Labels",
            "Etiquetas",
            "Story Points",
            "Custom field (Story Points)",
            "Custom field (Story point estimate)",
            "Due Date",
            "Due date",
            "Fecha de vencimiento",
            "Custom field (Start date)",
            "Parent",
            "Parent id",
            "Parent key",
            "Custom field (Epic Link)",
            "Sprint",
            "Fix Version/s",
            "Fix versions",
        ];
        for header in headers {
            assert!(Column::imported(header).is_some(), "{header:?}");
        }
        assert_eq!(Column::imported("Watchers"), None);
        assert_eq!(Column::imported("Creada"), None);
        assert_eq!(Column::imported(""), None);
    }
}
