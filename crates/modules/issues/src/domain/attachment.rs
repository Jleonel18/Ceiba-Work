//! Files attached to issues (E4-6, D82): what they are called, what they
//! are and how large they may be. Their content is only looked at here to
//! tell what they are; whoever stores them keeps it.

use std::fmt;

use ceiba_kernel::{Id, Timestamp};

use super::events::IssueEvent;
use super::issue::IssueId;
use super::references::{AccountId, OrganizationId, ProjectId};

/// The most bytes a file may have (D82): 10 MiB.
pub const MAX_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;

/// The most files an issue may have at the same time (D82).
pub const MAX_ATTACHMENTS: usize = 20;

/// The most characters the name of a file may have (D82).
pub const MAX_FILE_NAME_CHARS: usize = 255;

/// Identifier of an [`Attachment`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AttachmentId(Id);

impl AttachmentId {
    pub fn new(id: Id) -> Self {
        Self(id)
    }

    pub fn as_id(&self) -> Id {
        self.0
    }
}

impl fmt::Display for AttachmentId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Why a file cannot be attached as asked (D82).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentViolation {
    /// Its name is empty or only spaces.
    NameMissing,
    /// Its name has more than [`MAX_FILE_NAME_CHARS`] characters.
    NameTooLong,
    /// Its name is a path, or has characters that are not seen or that make
    /// it read as another.
    NameInvalid,
    /// It has no bytes.
    Empty,
    /// It has more than [`MAX_ATTACHMENT_BYTES`].
    TooLarge,
}

/// Whether the character reorders the text around it: `foto\u{202e}gpj.exe`
/// is read as `fotoexe.jpg`.
fn reorders_text(character: char) -> bool {
    matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn file_name(text: &str) -> Result<String, AttachmentViolation> {
    let name = text.trim();
    if name.is_empty() {
        return Err(AttachmentViolation::NameMissing);
    }
    if name.chars().count() > MAX_FILE_NAME_CHARS {
        return Err(AttachmentViolation::NameTooLong);
    }
    let is_path = matches!(name, "." | "..") || name.contains(['/', '\\']);
    if is_path
        || name
            .chars()
            .any(|one| one.is_control() || reorders_text(one))
    {
        return Err(AttachmentViolation::NameInvalid);
    }
    Ok(name.to_owned())
}

/// What a file is, told by its first bytes and never by its name nor by
/// whoever uploads it (D82): the images a browser shows without running
/// anything, or something to download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Png,
    Jpeg,
    Gif,
    Webp,
    Other,
}

impl FileKind {
    const ALL: [Self; 5] = [Self::Png, Self::Jpeg, Self::Gif, Self::Webp, Self::Other];

    fn of(content: &[u8]) -> Self {
        if content.starts_with(b"\x89PNG\r\n\x1a\n") {
            Self::Png
        } else if content.starts_with(b"\xff\xd8\xff") {
            Self::Jpeg
        } else if content.starts_with(b"GIF87a") || content.starts_with(b"GIF89a") {
            Self::Gif
        } else if content.starts_with(b"RIFF") && content.get(8..12) == Some(b"WEBP") {
            Self::Webp
        } else {
            Self::Other
        }
    }

    /// The media type it is stored and sent with.
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
            Self::Other => "application/octet-stream",
        }
    }

    /// The inverse of [`Self::media_type`]. One that is not known is only
    /// something to download.
    pub fn from_media_type(media_type: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.media_type() == media_type)
            .unwrap_or(Self::Other)
    }

    /// Whether it has a preview.
    pub fn is_image(self) -> bool {
        self != Self::Other
    }
}

/// What a new attachment is asked to be (D82).
#[derive(Debug, Clone, Copy)]
pub struct NewAttachment<'a> {
    pub id: AttachmentId,
    pub issue_id: IssueId,
    pub organization_id: OrganizationId,
    pub project_id: ProjectId,
    pub uploader: AccountId,
    pub file_name: &'a str,
    pub content: &'a [u8],
}

/// Who removes an attachment, from where, when, and the identifier of the
/// event it emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttachmentRemoval {
    pub event_id: Id,
    pub organization_id: OrganizationId,
    pub project_id: ProjectId,
    pub actor: AccountId,
    pub now: Timestamp,
}

/// A file attached to an issue (E4-6, D82), without its content. It never
/// changes: it is attached and removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    id: AttachmentId,
    issue_id: IssueId,
    uploader_id: AccountId,
    file_name: String,
    kind: FileKind,
    size: u64,
    created_at: Timestamp,
}

impl Attachment {
    /// Checks the file and builds the attachment with its `AttachmentAdded`
    /// event (D82). How many the issue already has is for whoever stores
    /// it, in the same transaction ([`MAX_ATTACHMENTS`]).
    pub fn attach(
        new: NewAttachment<'_>,
        event_id: Id,
        now: Timestamp,
    ) -> Result<(Self, IssueEvent), AttachmentViolation> {
        let file_name = file_name(new.file_name)?;
        if new.content.is_empty() {
            return Err(AttachmentViolation::Empty);
        }
        if new.content.len() > MAX_ATTACHMENT_BYTES {
            return Err(AttachmentViolation::TooLarge);
        }
        let event = IssueEvent::AttachmentAdded {
            event_id,
            organization_id: new.organization_id,
            project_id: new.project_id,
            issue_id: new.issue_id,
            attachment_id: new.id,
            file_name: file_name.clone(),
            account_id: new.uploader,
            occurred_at: now,
        };
        let attachment = Self {
            id: new.id,
            issue_id: new.issue_id,
            uploader_id: new.uploader,
            file_name,
            kind: FileKind::of(new.content),
            size: new.content.len() as u64,
            created_at: now,
        };
        Ok((attachment, event))
    }

    /// The `AttachmentRemoved` event of removing it.
    pub fn removed(&self, removal: AttachmentRemoval) -> IssueEvent {
        IssueEvent::AttachmentRemoved {
            event_id: removal.event_id,
            organization_id: removal.organization_id,
            project_id: removal.project_id,
            issue_id: self.issue_id,
            attachment_id: self.id,
            file_name: self.file_name.clone(),
            account_id: removal.actor,
            occurred_at: removal.now,
        }
    }

    /// The attachment as it was stored: no rule is checked again.
    pub fn restore(
        id: AttachmentId,
        issue_id: IssueId,
        uploader_id: AccountId,
        file_name: String,
        kind: FileKind,
        size: u64,
        created_at: Timestamp,
    ) -> Self {
        Self {
            id,
            issue_id,
            uploader_id,
            file_name,
            kind,
            size,
            created_at,
        }
    }

    pub fn id(&self) -> AttachmentId {
        self.id
    }

    pub fn issue_id(&self) -> IssueId {
        self.issue_id
    }

    pub fn uploader_id(&self) -> AccountId {
        self.uploader_id
    }

    /// The name of the file, to show it: nothing is stored under it.
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn kind(&self) -> FileKind {
        self.kind
    }

    /// In bytes.
    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_name_is_kept_without_the_spaces_around_it() {
        assert_eq!(file_name(" notas 🌱.txt ").unwrap(), "notas 🌱.txt");
        assert_eq!(file_name(".gitignore").unwrap(), ".gitignore");
        assert_eq!(file_name(&"á".repeat(255)).unwrap().chars().count(), 255);
    }

    #[test]
    fn a_name_that_is_a_path_or_deceives_is_refused() {
        for name in [
            "..",
            ".",
            "../claves",
            "a\\b",
            "a\0b",
            "a\tb",
            "foto\u{202e}gpj.exe",
            "a\u{2067}b",
        ] {
            assert_eq!(
                file_name(name),
                Err(AttachmentViolation::NameInvalid),
                "{name:?}"
            );
        }
        assert_eq!(file_name("\n \t"), Err(AttachmentViolation::NameMissing));
        assert_eq!(
            file_name(&"a".repeat(256)),
            Err(AttachmentViolation::NameTooLong)
        );
    }

    #[test]
    fn a_file_cut_before_its_mark_ends_is_not_an_image() {
        for content in [
            b"\x89PNG".as_slice(),
            b"GIF8",
            b"RIFF",
            b"RIFF\0\0\0\0WEB",
            b"RIFF\0\0\0\0WAVE",
            b"",
        ] {
            assert_eq!(FileKind::of(content), FileKind::Other, "{content:?}");
        }
    }

    #[test]
    fn a_media_type_that_is_not_known_is_only_downloaded() {
        for kind in FileKind::ALL {
            assert_eq!(FileKind::from_media_type(kind.media_type()), kind);
        }
        assert_eq!(FileKind::from_media_type("image/svg+xml"), FileKind::Other);
        assert_eq!(FileKind::from_media_type("text/html"), FileKind::Other);
    }
}
