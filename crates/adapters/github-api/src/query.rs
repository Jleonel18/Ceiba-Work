//! The questions. They are checked against the public schema of GitHub by
//! hand when they change: see D74.

pub(crate) const REPOSITORY: &str = "query($owner: String!, $name: String!) {
  repository(owner: $owner, name: $name) { nameWithOwner }
}";

pub(crate) const COMMITS: &str =
    "query($owner: String!, $name: String!, $after: String, $since: GitTimestamp) {
  repository(owner: $owner, name: $name) {
    defaultBranchRef { target { ... on Commit {
      history(first: 100, after: $after, since: $since) {
        pageInfo { hasNextPage endCursor }
        nodes { oid message url committedDate author { name user { login } } }
      }
    } } }
  }
}";

pub(crate) const BRANCHES: &str = "query($owner: String!, $name: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    refs(refPrefix: \"refs/heads/\", first: 50, after: $after) {
      pageInfo { hasNextPage endCursor }
      nodes {
        name
        repository { url }
        target { ... on Commit { history(first: 10) {
          nodes { oid message url committedDate author { name user { login } } }
        } } }
      }
    }
  }
}";

macro_rules! pulls {
    ($states:literal) => {
        concat!(
            "query($owner: String!, $name: String!, $after: String) {
  repository(owner: $owner, name: $name) {
    pullRequests(states: ",
            $states,
            ", first: 25, after: $after,
        orderBy: { field: UPDATED_AT, direction: DESC }) {
      pageInfo { hasNextPage endCursor }
      nodes {
        number title url state isDraft headRefName updatedAt reviewDecision
        author { login }
        recent: commits(last: 30) { nodes { commit {
          oid message url committedDate author { name user { login } }
        } } }
        latest: commits(last: 1) { nodes { commit { statusCheckRollup { state } } } }
      }
    }
  }
}"
        )
    };
}

pub(crate) const OPEN_PULLS: &str = pulls!("[OPEN]");
pub(crate) const CLOSED_PULLS: &str = pulls!("[MERGED, CLOSED]");
