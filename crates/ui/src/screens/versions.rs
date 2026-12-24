//! The versions of a project (E7-1, D84): the list, the dialog that creates
//! or edits one, and the confirmation of releasing one.

use crate::app::Ticket;
use crate::gateway::{Failure, Version, VersionState};
use crate::screens::account::Loadable;
use crate::screens::release_notes::OpenNotes;

/// What is wrong in the dialog of a version, shown beside its field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionFormError {
    NameMissing,
    NameTooLong,
    NameInvalidCharacter,
    /// `version_name_taken`: the project has another one with that name.
    NameTaken,
    DescriptionTooLong,
    DescriptionInvalidCharacter,
    DateMalformed,
}

impl VersionFormError {
    pub(crate) fn of(code: Option<&str>) -> Option<Self> {
        match code {
            Some("version_name_missing") => Some(Self::NameMissing),
            Some("version_name_too_long") => Some(Self::NameTooLong),
            Some("version_name_invalid_character") => Some(Self::NameInvalidCharacter),
            Some("version_name_taken") => Some(Self::NameTaken),
            Some("version_description_too_long") => Some(Self::DescriptionTooLong),
            Some("version_description_invalid_character") => {
                Some(Self::DescriptionInvalidCharacter)
            }
            Some("version_date_malformed") => Some(Self::DateMalformed),
            _ => None,
        }
    }

    /// Whether it is about the name, the description or the date.
    pub fn field(self) -> VersionField {
        match self {
            Self::NameMissing
            | Self::NameTooLong
            | Self::NameInvalidCharacter
            | Self::NameTaken => VersionField::Name,
            Self::DescriptionTooLong | Self::DescriptionInvalidCharacter => {
                VersionField::Description
            }
            Self::DateMalformed => VersionField::ReleaseDate,
        }
    }
}

/// A field of the dialog of a version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionField {
    Name,
    Description,
    ReleaseDate,
}

/// What an answer says that belongs to no field, in the dialog or above the
/// list. The list was read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionNotice {
    /// `changed_meanwhile`: in the dialog, what was typed is kept.
    ChangedMeanwhile,
    /// `version_released`: someone released it first.
    AlreadyReleased,
    /// `destination_not_unreleased`: the version chosen for the open issues
    /// no longer takes them.
    DestinationNotUnreleased,
    /// `version_has_open_issues`: the rules of the project do not let it be
    /// released with them (E2-6).
    OpenIssues,
    /// No answer: it may have been saved, and it is not sent again.
    Unreachable,
    /// Anything the screen has no words of its own for, explained by its
    /// kind (E19-3).
    Failed(Failure),
}

/// The dialog that creates or edits a version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionForm {
    /// The version edited, as it was when the dialog opened or was last
    /// reconciled; none creates one.
    pub(crate) opened: Option<Box<Version>>,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) release_date: String,
    pub(crate) error: Option<VersionFormError>,
    pub(crate) notice: Option<VersionNotice>,
    pub(crate) pending: Option<Ticket>,
}

impl VersionForm {
    pub(crate) fn create() -> Self {
        Self {
            opened: None,
            name: String::new(),
            description: String::new(),
            release_date: String::new(),
            error: None,
            notice: None,
            pending: None,
        }
    }

    pub(crate) fn edit(version: &Version) -> Self {
        Self {
            opened: Some(Box::new(version.clone())),
            name: version.name.clone(),
            description: version.description.clone().unwrap_or_default(),
            release_date: version.release_date.clone().unwrap_or_default(),
            ..Self::create()
        }
    }

    /// Moves the dialog to the version as it is now, after
    /// `changed_meanwhile`: a field left as it was takes the new value, and
    /// one that was typed keeps what was typed, as in the sprints (E6-1).
    pub(crate) fn reconcile(&mut self, now: &Version) {
        let Some(was) = self.opened.as_deref().map(Self::edit) else {
            return;
        };
        let new = Self::edit(now);
        if self.name == was.name {
            self.name = new.name;
        }
        if self.description == was.description {
            self.description = new.description;
        }
        if self.release_date == was.release_date {
            self.release_date = new.release_date;
        }
        self.opened = new.opened;
    }

    pub fn is_editing(&self) -> bool {
        self.opened.is_some()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    /// `YYYY-MM-DD`, or empty.
    pub fn release_date(&self) -> &str {
        &self.release_date
    }

    pub fn error(&self) -> Option<VersionFormError> {
        self.error
    }

    pub fn notice(&self) -> Option<VersionNotice> {
        self.notice
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }
}

/// The confirmation of releasing a version, with where its open issues go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionReleasing {
    pub(crate) version: Box<Version>,
    pub(crate) move_to: Option<String>,
    pub(crate) pending: Option<Ticket>,
}

impl VersionReleasing {
    pub(crate) fn new(version: &Version) -> Self {
        Self {
            version: Box::new(version.clone()),
            move_to: None,
            pending: None,
        }
    }

    pub fn version(&self) -> &Version {
        &self.version
    }

    /// Where the open issues go: another unreleased version, or none.
    pub fn move_to(&self) -> Option<&str> {
        self.move_to.as_deref()
    }

    pub fn is_sending(&self) -> bool {
        self.pending.is_some()
    }
}

/// The versions of the project open, and what is being done with them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versions {
    pub(crate) list: Loadable<Vec<Version>>,
    pub(crate) loading: Option<Ticket>,
    pub(crate) form: Option<VersionForm>,
    pub(crate) releasing: Option<VersionReleasing>,
    /// The release notes on screen (E7-2, D85).
    pub(crate) notes: Option<OpenNotes>,
    pub(crate) notice: Option<VersionNotice>,
}

impl Default for Versions {
    fn default() -> Self {
        Self {
            list: Loadable::Loading,
            loading: None,
            form: None,
            releasing: None,
            notes: None,
            notice: None,
        }
    }
}

impl Versions {
    /// The versions as the server lists them, by age; [`Self::in_order`]
    /// gives them as the tab shows them.
    pub fn list(&self) -> &Loadable<Vec<Version>> {
        &self.list
    }

    /// The versions as the tab shows them: what is left to release first.
    pub fn in_order(&self) -> Vec<&Version> {
        let mut versions: Vec<&Version> = self.list.loaded().into_iter().flatten().collect();
        versions.sort_by_key(|version| version.state == VersionState::Released);
        versions
    }

    /// The unreleased ones: the only ones an issue may go to.
    pub fn unreleased(&self) -> Vec<&Version> {
        self.list
            .loaded()
            .into_iter()
            .flatten()
            .filter(|version| version.state == VersionState::Unreleased)
            .collect()
    }

    /// The version with that identifier, if the list read has it.
    pub fn find(&self, id: &str) -> Option<&Version> {
        self.list.loaded()?.iter().find(|version| version.id == id)
    }

    /// Whether a dialog is open over the list.
    pub(crate) fn has_dialog(&self) -> bool {
        self.form.is_some() || self.releasing.is_some() || self.notes.is_some()
    }

    /// Whether this text of the notes reached the clipboard (E7-2), once
    /// it was copied; none if these notes were not.
    pub fn notes_copied(&self, text: &str) -> Option<bool> {
        self.notes
            .as_ref()?
            .copied
            .as_ref()
            .filter(|(copied, _)| copied == text)
            .map(|(_, reached)| *reached)
    }

    /// Where the open issues of the version being released may go.
    pub fn destinations(&self) -> Vec<&Version> {
        let Some(releasing) = &self.releasing else {
            return Vec::new();
        };
        let mut versions = self.unreleased();
        versions.retain(|version| version.id != releasing.version.id);
        versions
    }

    pub fn form(&self) -> Option<&VersionForm> {
        self.form.as_ref()
    }

    pub fn releasing(&self) -> Option<&VersionReleasing> {
        self.releasing.as_ref()
    }

    pub fn notice(&self) -> Option<VersionNotice> {
        self.notice
    }
}
