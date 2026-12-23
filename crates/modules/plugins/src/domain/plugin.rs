/// What Ceiba is used for: the first question of a new installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceUse {
    /// One person, for their own work.
    Personal,
    /// Several people on a server of their own.
    Team,
}

impl WorkspaceUse {
    /// The name it is stored and sent with.
    pub fn id(self) -> &'static str {
        match self {
            Self::Personal => "personal",
            Self::Team => "team",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        [Self::Personal, Self::Team]
            .into_iter()
            .find(|known| known.id() == id)
    }
}

/// The plugins of Ceiba, those that exist and those planned.
///
/// To add one: a variant here, in [`Self::ALL`] and in each `match` below,
/// and its words in the texts of the interface. When its code is in the
/// build, [`Self::is_ready`] says so, and it works for every organization
/// that had chosen it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Plugin {
    /// The bell (E9).
    Notifications,
    /// Notifications by email (E15).
    Email,
    /// Branches, commits and pull requests on each issue (E12).
    GitHub,
    /// The assistant of each person, such as Claude Code, works in their
    /// projects (E14-7).
    Mcp,
    /// Summaries and a chat over the projects (E14).
    Ai,
}

impl Plugin {
    /// Every plugin, in the order they are offered.
    pub const ALL: [Self; 5] = [
        Self::Notifications,
        Self::Email,
        Self::GitHub,
        Self::Mcp,
        Self::Ai,
    ];

    /// The name it is stored and sent with. It never changes.
    pub fn id(self) -> &'static str {
        match self {
            Self::Notifications => "notifications",
            Self::Email => "email",
            Self::GitHub => "github",
            Self::Mcp => "mcp",
            Self::Ai => "ai",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.id() == id)
    }

    /// Whether this version of Ceiba has it. One that is not ready can be
    /// chosen all the same: the choice waits for it.
    pub fn is_ready(self) -> bool {
        match self {
            Self::Notifications | Self::Email | Self::GitHub | Self::Mcp | Self::Ai => true,
        }
    }

    /// Whether it makes no sense for one person alone (D69).
    pub fn is_for_teams(self) -> bool {
        match self {
            Self::Notifications | Self::Email => true,
            Self::GitHub | Self::Mcp | Self::Ai => false,
        }
    }

    /// Whether it is offered already ticked to a team. Nothing is to one
    /// person: whoever works alone needs none.
    pub fn is_suggested_to_teams(self) -> bool {
        match self {
            Self::Notifications => true,
            Self::Email | Self::GitHub | Self::Mcp | Self::Ai => false,
        }
    }

    /// Whether each project turns it on or off (E11-3). Emails are not of a
    /// project: they carry the notifications of all of them, and each person
    /// decides on theirs.
    pub fn is_per_project(self) -> bool {
        match self {
            Self::Notifications | Self::GitHub | Self::Mcp | Self::Ai => true,
            Self::Email => false,
        }
    }

    /// The plugin it does nothing without.
    pub fn needs(self) -> Option<Self> {
        match self {
            Self::Email => Some(Self::Notifications),
            Self::Notifications | Self::GitHub | Self::Mcp | Self::Ai => None,
        }
    }

    /// Whether it works only on a server: the desktop alone does not offer
    /// it, because nobody can reach it from outside, nor has it a mail
    /// server.
    pub fn needs_server(self) -> bool {
        match self {
            Self::Email | Self::Mcp => true,
            Self::Notifications | Self::GitHub | Self::Ai => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plugin_is_found_by_its_id_and_suggested_with_what_it_needs() {
        for plugin in Plugin::ALL {
            assert_eq!(Plugin::from_id(plugin.id()), Some(plugin));
            if let Some(needed) = plugin.needs() {
                assert!(!plugin.is_suggested_to_teams() || needed.is_suggested_to_teams());
                assert!(plugin.is_for_teams() || !needed.is_for_teams());
            }
        }
        assert_eq!(Plugin::from_id("other"), None);
        assert_eq!(WorkspaceUse::from_id("other"), None);
    }
}
