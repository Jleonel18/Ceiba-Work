use std::collections::{BTreeMap, BTreeSet};

use ceiba_kernel::Timestamp;

use super::{Activity, Commit, mentions};

macro_rules! named {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $id:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($variant),+ }

        impl $name {
            /// The name it is stored and sent with.
            pub fn id(self) -> &'static str {
                match self { $(Self::$variant => $id),+ }
            }

            pub fn from_id(id: &str) -> Option<Self> {
                match id { $($id => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

named!(
    /// Where a pull request is.
    PullState {
        Draft => "draft",
        Open => "open",
        Merged => "merged",
        Closed => "closed",
    }
);
named!(
    /// How the checks (CI) of a pull request are.
    Checks {
        Pending => "pending",
        Success => "success",
        Failure => "failure",
    }
);
named!(
    /// What the reviewers of a pull request say.
    Review {
        Required => "required",
        Approved => "approved",
        ChangesRequested => "changes_requested",
    }
);

/// How a pull request is. Without checks, or without reviews asked for,
/// nothing is said of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PullStatus {
    pub state: PullState,
    pub checks: Option<Checks>,
    pub review: Option<Review>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    Pull(PullStatus),
    Branch,
    Commit,
}

impl LinkKind {
    /// The name it is stored and sent with.
    pub fn id(self) -> &'static str {
        match self {
            Self::Pull(_) => "pull",
            Self::Branch => "branch",
            Self::Commit => "commit",
        }
    }
}

/// What tells apart the links of a repository.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LinkKey {
    /// The one of [`LinkKind::id`].
    pub kind: &'static str,
    /// The number of a pull request, the name of a branch, the hash of a
    /// commit.
    pub external_id: String,
    pub issue_number: u32,
}

/// Something of GitHub that names an issue of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub kind: LinkKind,
    pub external_id: String,
    pub issue_number: u32,
    pub title: String,
    pub url: String,
    /// The user of GitHub, or the name of the author of a commit.
    pub author: Option<String>,
    pub updated_at: Option<Timestamp>,
}

/// The longest title that is kept; nobody reads more in an issue.
const MAX_TITLE: usize = 300;

impl Link {
    pub fn key(&self) -> LinkKey {
        LinkKey {
            kind: self.kind.id(),
            external_id: self.external_id.clone(),
            issue_number: self.issue_number,
        }
    }
}

/// What to store for `activity`, knowing what is stored: the links that are
/// gone and those that are new or changed. `is_ours` says whether a key is,
/// or was, the one of the project.
pub fn changes(
    known: &[Link],
    activity: &Activity,
    is_ours: impl Fn(&str) -> bool,
) -> (Vec<LinkKey>, Vec<Link>) {
    let issues = |text: &str| -> BTreeSet<u32> {
        mentions(text)
            .filter(|mention| is_ours(&mention.project_key))
            .map(|mention| mention.number)
            .collect()
    };
    let mut now: BTreeMap<LinkKey, Link> = BTreeMap::new();
    let mut add = |link: Link| {
        now.insert(link.key(), link);
    };
    let of_pulls = activity.pulls.iter().flat_map(|pull| &pull.commits);
    let of_branches = activity.branches.iter().flat_map(|branch| &branch.commits);
    for commit in activity.commits.iter().chain(of_pulls).chain(of_branches) {
        for issue_number in issues(&commit.message) {
            add(link_of(commit, issue_number));
        }
    }
    for branch in &activity.branches {
        for issue_number in issues(&branch.name) {
            add(Link {
                kind: LinkKind::Branch,
                external_id: branch.name.clone(),
                issue_number,
                title: branch.name.clone(),
                url: branch.url.clone(),
                author: None,
                updated_at: branch.commits.first().map(|commit| commit.committed_at),
            });
        }
    }
    for pull in &activity.pulls {
        let mut named = issues(&pull.title);
        named.extend(issues(&pull.branch));
        for commit in &pull.commits {
            named.extend(issues(&commit.message));
        }
        for issue_number in named {
            add(Link {
                kind: LinkKind::Pull(pull.status),
                external_id: pull.number.to_string(),
                issue_number,
                title: shortened(&pull.title),
                url: pull.url.clone(),
                author: pull.author.clone(),
                updated_at: Some(pull.updated_at),
            });
        }
    }

    // Only what GitHub spoke of can be gone.
    let pulls: BTreeSet<String> = activity
        .pulls
        .iter()
        .map(|pull| pull.number.to_string())
        .collect();
    let gone = known
        .iter()
        .filter(|link| match link.kind {
            LinkKind::Pull(_) => pulls.contains(&link.external_id),
            LinkKind::Branch => activity.all_branches,
            LinkKind::Commit => false,
        })
        .map(Link::key)
        .filter(|key| !now.contains_key(key))
        .collect();
    let known: BTreeMap<LinkKey, &Link> = known.iter().map(|link| (link.key(), link)).collect();
    now.retain(|key, link| known.get(key).is_none_or(|before| *before != link));
    (gone, now.into_values().collect())
}

fn link_of(commit: &Commit, issue_number: u32) -> Link {
    let headline = commit.message.lines().next().unwrap_or_default();
    Link {
        kind: LinkKind::Commit,
        external_id: commit.sha.clone(),
        issue_number,
        title: shortened(headline.trim()),
        url: commit.url.clone(),
        author: commit.author.clone(),
        updated_at: Some(commit.committed_at),
    }
}

fn shortened(title: &str) -> String {
    title.chars().take(MAX_TITLE).collect()
}
