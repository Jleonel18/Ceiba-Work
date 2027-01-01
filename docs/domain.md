English · [Español](domain.es.md)

# Ceiba Work domain

Domain model derived from the user stories (Notion, page “Historias de Usuario”). Names in code are in English; in parentheses, the Spanish term the stories use.

## Ubiquitous language

| Term (code)                               | In the stories                                                                                  | Meaning                                                                                                                            |
| ----------------------------------------- | ----------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `Account`                                 | account, user (Spanish UI: «cuenta», «usuario»)                                                 | Global identity on a server: username, email, password and sessions. It has no role. It can belong to a person or to a service.    |
| `Organization`                            | organization (Spanish UI: «organización»)                                                       | Where the work lives: name, team code and exactly one `Owner`.                                                                     |
| `OrganizationMember` / `OrganizationRole` | organization member (Spanish UI: «miembro de la organización»)                                  | Account-organization link with role `Owner`, `Admin` or `Member`.                                                                  |
| `OwnershipTransfer`                       | transfer of the ownership (Spanish UI: «transferencia de la propiedad»)                         | The ownership of an organization, offered by its `Owner` to another member, who accepts or rejects it (E18-5, D102).               |
| `KnownDevice`                             | known device (Spanish UI: «dispositivo conocido»)                                               | Browser or app from which an account has already signed in successfully. It has its own count of failed sign-ins (E1-11, D28).     |
| `TeamCode`                                | team code (Spanish UI: «código del equipo»)                                                     | An organization's invitation to sign up and join it.                                                                               |
| `Project`                                 | project (Spanish UI: «proyecto»)                                                                | Container of an organization's issues, with a key that is unique within it (`APP`).                                                |
| `ProjectCode`                             | project code (Spanish UI: «código del proyecto»)                                                | A project's invitation: members of its organization join with it as `Member` (E3-5).                                               |
| `Membership` / `Role`                     | member, role (Spanish UI: «miembro», «papel»)                                                   | Account-project link with role `Admin`, `Member` or `ReadOnly`.                                                                    |
| `OrganizationStanding`                    | standing in the organization (Spanish UI: «situación en la organización»)                       | Copy in `projects` of whether an account can work in an organization, with the revision and the admission of its membership (D25). |
| `Issue`                                   | issue (Spanish UI: «tarea», «incidencia»)                                                       | Unit of work. Its key is `APP-12`.                                                                                                 |
| `IssueType`                               | epic, story, task, bug, subtask (Spanish UI: «épica», «historia», «tarea», «error», «subtarea») | Type of the issue.                                                                                                                 |
| `Status` / `StatusCategory`               | status, category (Spanish UI: «estado», «grupo»)                                                | Workflow status; its category is to do, in progress or done.                                                                       |
| `BoardColumn`                             | column (Spanish UI: «columna»)                                                                  | Board column; it groups one or more statuses.                                                                                      |
| `Sprint`                                  | sprint (Spanish UI: «sprint»)                                                                   | Planned iteration of a project, with an optional goal and dates; it can become active and be closed.                               |
| `Version`                                 | version (Spanish UI: «versión»)                                                                 | Release; publishing it generates notes.                                                                                            |
| `Rank`                                    | order (Spanish UI: «orden»)                                                                     | Position of the issue in the backlog and on the board.                                                                             |
| `Worklog`                                 | time worked (Spanish UI: «tiempo trabajado»)                                                    | Record of time spent on an issue.                                                                                                  |
| `Watcher`                                 | watch (Spanish UI: «observar»)                                                                  | An account's preference to watch an issue; the permission needed is to see it.                                                     |
| `ChangeEvent`                             | history, activity (Spanish UI: «historial», «actividad»)                                        | Something that happened to an issue or project; the history is a filtered view of these events.                                    |
| `Notification`                            | notification (Spanish UI: «aviso»)                                                              | A `ChangeEvent` addressed to an account.                                                                                           |
| `SavedFilter`                             | saved filter (Spanish UI: «filtro guardado»)                                                    | Named JQL query, private or shared.                                                                                                |
| `AutomationRule`                          | rule (Spanish UI: «regla»)                                                                      | Trigger, conditions and actions.                                                                                                   |

Three words with a precise meaning:

- **Server:** where the system is hosted. It has no roles in the application; hosting matters keep the word (PostgreSQL on the server, the browser as the server's client, a username unique on the server).
- **Deactivate:** done by the person to their own account; it applies across the whole server.
- **Expel:** done by the owner or an admin to a member of their organization.

## Roles and permissions

Three independent levels:

- **Server:** no roles in the application. HTTPS, backups, installing plug-ins and the email service are handled by whoever runs the server.
- **Organization:** `Owner`, `Admin` and `Member`. The permissions live in a single place, `OrganizationRole::allows(action)`, and each use case authorizes with the actor's role in the organization it acts on:

| Action                                         | Owner | Admin                 | Member         |
| ---------------------------------------------- | ----- | --------------------- | -------------- |
| See who belongs to the organization            | yes   | yes                   | yes            |
| See members' email                             | yes   | yes                   | only their own |
| Create projects                                | yes   | yes                   | yes            |
| See and open the projects they are a member of | yes   | yes                   | yes            |
| See and regenerate the team code               | yes   | yes                   | no             |
| Change the name of the organization (E18-8)    | yes   | yes                   | no             |
| Generate a code to reset someone's password    | yes   | yes                   | no             |
| Expel and readmit members                      | yes   | yes, except the Owner | no             |
| Appoint and remove admins                      | yes   | yes                   | no             |
| See all the projects and become an admin of any (E3-4) | yes   | yes                   | no             |
| Configure the organization's AI                | yes   | yes                   | no             |
| See and choose the plugins (E11-4), and erase the data of one turned off (E11-2) | yes   | yes                   | no             |
| Leave the organization on one's own (E18-9)    | no, they transfer it first | yes | yes            |
| Transfer ownership and delete the organization | yes   | no                    | no             |

Each organization has exactly one `Owner`, who cannot be expelled or lose the role except by transferring ownership (D22, D102). Whoever it is offered to, whatever their role, accepts or rejects it. Besides the domain, the save checks this in the same atomic operation: it rejects a second `Owner` and giving the existing one another role (D26).

- **Project:**

| Action                                                                         | `ProjectAction`      | Admin | Member | ReadOnly |
| ------------------------------------------------------------------------------ | -------------------- | ----- | ------ | -------- |
| View project, issues, reports, search                                          | `ViewProject`        | yes   | yes    | yes      |
| Create, edit, move, comment, attach, log time                                  | `WriteIssues`        | yes   | yes    | no       |
| Delete issues and bulk changes                                                 | `DeleteIssues`       | yes   | yes    | no       |
| Manage sprints and versions                                                    | `ManagePlanning`     | yes   | yes    | no       |
| Export CSV                                                                     | `ExportData`         | yes   | yes    | yes      |
| Import CSV (creating missing statuses requires `ConfigureProject`)             | `ImportData`         | yes   | yes    | no       |
| Configure workflow, board, automation                                          | `ConfigureProject`   | yes   | no     | no       |
| Manage members and their roles; see and regenerate the code (E3-1, E3-2, E3-5) | `ManageMembers`      | yes   | no     | no       |
| Manage project plugins and repositories                                        | `ManageIntegrations` | yes   | no     | no       |
| Rename or delete the project, change its rules                                 | `AdministerProject`  | yes   | no     | no       |

This table lives in a single place, `Role::allows(ProjectAction)`, with one row per action and one column per role: adding an action or a role does not compile until its row or column is decided (D26). Every use case that acts on a project the actor is already a member of authorizes with it in the application layer, and the other modules (issues, workflow, sprints) ask the same question with the `CheckProjectPermission` query, which answers “allowed” (with the role), “not permitted” or “not found”. Anyone who is not a member of the project, or whose membership no longer counts, gets “not found”; the organization's owner has no permissions either in a project they are not a member of: they and the organization's admins first enter it as `Admin` with `BecomeProjectAdmin` (E3-4, D104). Whoever creates a project becomes its `Admin`. The exception is joining with the project code (`JoinProjectWithCode`, E3-5): it does not require being a member, but being able to work in the project's organization and having its code. Someone who joins this way for the first time becomes a `Member`; someone who is already a member gets “You're already a member of this project.” (`AlreadyMember`) and keeps their role; and someone removed from the project by an admin other than themselves cannot come back with the code until an admin adds them again; someone who removed themselves, even an admin, can come back with the code (D33). Creating projects is an organization permission, not a project one: any active member of the organization has it (D24). In local mode there is a single user, Owner of their only organization, with all permissions.

## Aggregates and invariants

### identity

- **`Account`** — global identity on the server, with no role. `username` is unique and immutable as the sign-in identifier (the repository refuses to save a second account with the same one, even if both arrive at once); `email` is required and unique on the server (D8), stored trimmed and in lowercase; it cannot be used to sign in. The exception is the local account of local mode (`Account::local`, D63): username only, without email or password; it never signs in and has no sessions, and it is created with its organization, as Owner, by `OpenLocalWorkspace`. Its `active` flag is decided by the person themselves: a deactivated account cannot sign in or receive new assignments in any organization, but keeps its history, and is reactivated with its username and password (E1-10, D103). Deactivating and reactivating also increment the credential version, so nothing opened before works again, and neither the Owner of an organization nor the local account can be deactivated. To change their password the person types the current one, and the new one must be different; the `PasswordChanged` event carries neither the password nor its hash. Each password change increments the account's credential version by one; a copy of the account read before a change cannot be saved over it. Someone who forgot their password resets it with a one-time code given by the owner or an admin of their organization (E1-6), who never learn the new password.
- **`Organization`** — where the work lives. It has a name (1 to 80 characters, no leading or trailing spaces), its own `TeamCode`, unique on the server, and exactly one `Owner`. It is founded with `Organization::found`, which returns the organization, its `Owner` member and the events; it is never born without an Owner. The first person on a new server founds it when creating their account (E1-1). The owner or an admin regenerates its code with `regenerate_team_code` (E1-8): from then on only the new one admits anyone, and those who already belonged stay in. They also change its name with `rename` (E18-8): the owner always, and an admin only if it still has the name they saw (D108). Each change increments its revision by one, and a save made with a stale copy is rejected. Only the Owner deletes it.
- **`OrganizationMember`** — one per account and organization, with role `Owner`, `Admin` or `Member`. It is only born inside an organization: when founding it (`Owner`) or when joining with its code (`Organization::admit_with_code`, always `Member`); `restore` is only for reading it from the database. `Admin` is reached through a role change (`change_role`, E18-4, D101) and `Owner` through a transfer (`OwnershipTransfer`). The Owner cannot be expelled or have the role taken away; they stop being Owner when another active member accepts ownership, and remain as Admin. An expulsion keeps the history, prevents joining again with the code and is reverted by readmitting (E1-7): `expel` and `readmit` are methods of the member, nobody expels themselves, `OrganizationRole::can_be_expelled` says the Owner never can be, and whoever comes back comes back as `Member`. Anyone but the Owner leaves on their own with `leave` (E18-9, D109, `OrganizationRole::may_leave`), and comes back with the code (`Organization::take_back_with_code`) as `Member`; `expel` also works on whoever left, to keep them from coming back. Whoever is out (`absence`: expelled or left) cannot do anything in the organization. Each change increments its revision by one, and a save made with a stale copy is rejected. Its admission revision (`admission_revision`) is the revision at which its current period in the organization began: 1 on joining, and the new revision on being readmitted or coming back; changing role does not change it. Other modules store it with what they grant the member, so that what was granted before a readmission stops being valid (D25).
- **`OwnershipTransfer`** — the ownership of an organization that its Owner offers to another member (E18-5, D102). The recipient belongs to the same organization, is neither expelled nor gone, and is not the Owner. It lasts 7 days and only counts during the period of the recipient it was offered in (`admission_revision`) and while their password does not change (`credential_version`). The recipient accepts it (`accept` leaves them as Owner and the previous one as Admin) or rejects it, and the Owner may cancel it. There is at most one per organization.
- **`Username`** — 3 to 32 characters; only unaccented lowercase letters (`a`–`z`), digits, period, underscore and hyphen. It starts with a letter and ends with a letter or digit, with no two special characters in a row. It is not normalized: a name with uppercase letters is rejected.
- **`Password`** — at least 8 characters, one uppercase letter, one lowercase letter and one special symbol (any character that is not a letter, digit or space). Only its hash is stored, with Argon2id (D20). The policy applies when choosing the password, not when using it.
- **`Session`** — an account's sign-in from a device, with an optional name (“laptop”) to recognize it. It lasts 30 days from when it starts; the session policy allows renewing it with use, at most once a day. Its state is active, revoked or expired. Only its owner sees it and signs it out. The token is handed out once on sign-in and only its hash is stored. Changing the password revokes the account's other sessions and leaves the session it was changed from active; resetting it (E1-6) also revokes them. Each session stores the credential version it started with and only works while the account stays at that version.
- **`PasswordReset`** — one-time code so that a person who forgot their password can choose another (E1-6). It is generated by the owner or an admin of an organization for a member of it who does not belong to another organization and is not the owner of any, never for themselves, and they get it to the person; once email exists (E15-1), it will be sent to their address. It works once, for 24 hours, and only while the account does not change its password: it stores the credential version it was generated with. It also stops working when whoever generated it may no longer generate codes in an organization of the person (D101), or once the person joins another one (E18-2, D105). Only its hash is stored. Generating it changes nothing else; using it sets the password the person chooses and signs out all of the account's sessions.
- **`LoginAttempts`** — consecutive failed sign-ins for a username, whether or not it has an account (E1-11). Each attempt is counted before checking the password; after 5 you have to wait 1 minute, doubling with each further failure, up to 15 minutes; a successful sign-in or an hour without attempts resets it to zero. It is never permanent and emits no events (D28).
- **`KnownDevice`** — device from which an account signed in successfully (E1-11). It receives a secret mark of which only the hash is stored. Attempts that bring it, if it belongs to that same account and has not expired, are counted in the device's own counter with the same rules as `LoginAttempts`, so anonymous failures do not make it wait. The mark never lets anyone in without a password. It expires after a year without use; each account keeps at most 20, and the least recently used one is dropped. Changing the password forgets the account's devices except the one it was changed from, and choosing one with a one-time code forgets them all (D28).
- **`TeamCode`** — an organization's sign-up code, which its team shares so that only those who have it can join. It is generated when founding the organization; whoever joins with it does so as `Member`. It is unique on the server and only valid on the server that generated it. It is 12 characters in three groups (`K7QM-2XRD-9TFA`), with no letters or digits that can be confused. The owner and admins can always see it to copy and share it; that is why it is stored readable, not as a hash. Regenerating it invalidates the previous one.
- **`AccessToken`** — personal token with which an application acts as a person in one organization (E1-12, D73). It has a name (1 to 60 characters, on one line) and an `AccessLevel`: `Read` or `Write`; it never allows more than the person. It lasts a year and stops working when revoked, when the password changes and while the person is expelled. Only its hash is kept.
- **`ApiToken`** — token of a service account (E1-9, planned); it inherits at most its permissions.

### projects

- **`Project`** — belongs to an organization. Any active member of it creates it with `Project::create` (`OrganizationAction::CreateProjects`), and becomes its `Admin`: a project is never born without an admin (E2-1). It has a name (1 to 80 characters, no leading or trailing spaces) and a `key` (`ProjectKey`) unique **within its organization** (D24): 2 to 10 characters, unaccented letters `A`–`Z` and digits, starting with a letter, stored in uppercase. It can have a description (plain text, up to 2000 characters). Its admins change the three with `edit` (E2-4, D68): when the key changes, the previous one remains as a permanent alias and no other project in the organization can reuse it. They can also delete it, for everyone and for good (`delete`, E2-3): its keys are free again and nobody can reach its issues, its sprints or its workflow. It stores the template it was created with. The counter that numbers its issues is not its own: `issues` keeps it (D40). Each change increments its revision by one. It has a `ProjectCode` from creation, unique on the server and in the team code's format; only its admins see and regenerate it (`regenerate_code`), and regenerating it increments its members revision, like any change to who can join (E3-5, D33).
- **`Membership`** — one per account and project, with `Role` `Admin`, `Member` or `ReadOnly` and its account's admission in the organization at the time it was granted. It only counts while the account can work in the organization within that same admission (`is_valid_under`): neither after an expulsion or a departure, nor after coming back from either. It is born with the project for its creator, as `Admin`, or when a project admin adds someone who can work in the organization, with the role they choose (E3-1); `restore` is only for reading it from the database. A project admin can later change its role (E3-2) only while it counts; the membership keeps its admission, so access that is no longer valid has to be granted again. Removing someone deletes their membership; their history remains in the events (D25). If an admin other than the person themselves removes them (`MembershipChange::RemovedByAdmin`), the save remembers it and the project code does not let them back in until an admin adds them again. A member of the organization joins with the project code (`join_with_code`) as `Member`, with themselves as the author of `MemberAdded`; someone who is already a member gets “You're already a member of this project.” (`AlreadyMember`) and keeps their role (E3-5, D33). Whoever administers the organization makes themselves `Admin` with `Project::become_admin`, as the author of the event, whether or not they were a member (E3-4, D104). There is always at least one `Admin` whose membership counts; an admin membership that no longer counts is not one. The project is born with one: the save rejects creating a project whose creator membership is not `Admin` (D26). Adding, removing or changing someone's role goes through the `Project` and increments its members revision by one, which is checked on save. Whoever is expelled from the organization, or leaves it, leaves all of its projects, and if they were the only `Admin` of one, the organization's Owner becomes `Admin`: their role is raised if their membership counts and, if they have none or it no longer counts, they get a new one (D25, D26). Each change increments its revision by one.
- **`OrganizationStanding`** — copy that `projects` keeps of whether an account can work in an organization (active account, member, not expelled), with the revision of its membership in `identity` as the version and its admission revision. It is refreshed with every change to that membership and is only replaced by a higher version. Saving members checks it atomically: a membership that would not count is not added, and one that does count is not deleted by cleanup (D25).
- **`ProjectTemplate`** — Scrum, Kanban or bug tracking (E2-7, D83). It only defines the initial configuration, which today is the statuses and the mode of the board; after that the project is edited freely. The project stores the template and `ProjectCreated` carries it, and each module prepares its part from it (D24). Scrum brings the statuses “To do” (to do), “In progress” (in progress) and “Done” (done, the default done status), named in the language in which the project's creator uses the interface (D37), a sprint board with one column per status, and the types epic, story, task, bug and subtask. Bug tracking only changes the statuses, and Kanban also starts with the continuous board (E5-3, D100). Their statuses are “Pending”, “Ready to start”, “In progress”, “In review” and “Done”, and “New”, “Confirmed”, “In progress”, “To verify”, “Resolved” (the default done status) and “Discarded”.
- **`ProjectRules`** — settings decided by the project admin. The first three exist (E2-6, D86); the last one waits for the view that shows that progress:

| Rule                                 | Default                                                     | Alternative          |
| ------------------------------------ | ----------------------------------------------------------- | -------------------- |
| Parallel active sprints              | no (one at a time)                                          | allow several        |
| Deleting an issue with subtasks      | also deletes the subtasks, with a warning                   | prevent the deletion |
| Releasing a version with open issues | ask: move them to another version or leave them unversioned | prevent the release  |
| Epic progress and roadmap            | by number of issues                                         | by points            |

### workflow

- **`Workflow`** — one per project, with free transitions between statuses. It must have at least one status in each category. One of the done-category statuses is the **default done status** (used by `#done` and the rules). It is born from the template on receiving `ProjectCreated` and emits `WorkflowCreated`, with the project's creator as the actor (D37).
- **`Status`** — its name has 1 to 40 characters, no leading or trailing spaces, and is not repeated in the workflow, case-insensitively. The default done status cannot be removed or change category. It cannot be deleted while it has visible issues (deleted ones do not count); they have to be moved first. Removing it takes three steps (D42): first it is marked **retiring** (`StatusRetiring`), and from then on it is not the initial status of any new issue and cannot be renamed, change category or become the default done status; then `workflow` asks `issues`, through a port of its own and without importing its domain, to retire it for that mark, and `issues` counts the issues and decides in the same operation, once per mark; with “retired” it is removed (`StatusRemoved`) and with “has issues” it returns to the workflow (`StatusRetirementCancelled`). A status left retiring is only finished by the reaction to `StatusRetiring`, or by an admin removing it again. Each category keeps at least one status that is not retiring, and the default done status is not retired (D37, D40, D42). Its changes emit `StatusAdded`, `StatusRenamed`, `StatusCategoryChanged`, `StatusesReordered`, `StatusRetiring`, `StatusRetirementCancelled`, `StatusRemoved` and `DefaultDoneStatusChanged`.
- **`Board`** — `Sprint` or `Kanban` mode: by sprints, or continuous, where no sprint is started and the planned ones are kept but not shown. The project admin chooses it, which emits `BoardModeChanged` (E5-3, D100). Each `BoardColumn` groups one or more consecutive statuses: every status is in exactly one column and none is empty. A column with a single status is called like it; one with several has its own name, of 1 to 40 characters. The project admin configures them all at once, which emits `BoardColumnsConfigured` (E5-5, D98). It can have an issue limit, a whole number from 1 to 999 that belongs to the column and is configured with it; exceeding it does not block, it is only flagged (E5-2, D99). By default there is one column per status. Switching from `Sprint` to `Kanban` requires closing the active sprints first; going back is always possible.

### issues

- **`Issue`** — hierarchy: epic → story, task or bug → subtask. Any project member who can write in it (`WriteIssues`: admin and member, not read-only) creates it with `Issue::create`, and it is born without assignee, priority, points, sprint, labels or dates (E4-1, D40). Rules:
  - its key is `<project key>-<number>` (`PC-1`): the number starts at 1 in each project, goes up one by one and is never reused, not even after a deletion; the counter belongs to `issues`, one row per project that is advanced in the same transaction as the save, and a rejected creation does not use up a number. The key is composed on read, with the project's current key;
  - its title is required, stored without leading or trailing spaces and has 1 to 255 characters; its description is optional, in Markdown, and stored exactly as written;
  - it is born in the first status of the workflow's “to do” category according to their order (D37), a subtask too, without inheriting its parent's; if the workflow is not ready yet, it is not created (“not ready yet”);
  - it is born with its creator as reporter, creation and last-update dates in UTC (the same) and revision 1, and emits `IssueCreated`; `Issue::create` returns an unnumbered draft (`IssueDraft`) and the repository numbers it with `IssueDraft::numbered` in the same transaction that saves it (D40);
  - a subtask always has a parent, and it cannot be an epic or another subtask; a story, a task or a bug can have an epic as parent, and only an epic; the parent exists and belongs to the same project (one from another project behaves like one that does not exist);
  - an epic has no parent, sprint or points;
  - a subtask inherits its parent's sprint: it has no sprint of its own and is wherever its parent is (D55);
  - the assignee must be an active member of the project with a role that allows writing;
  - the status belongs to the same project's workflow;
  - every change of fields or status increments the revision and emits an event; changing only the order does not increment the revision or change `updated_at`.
  - **Order (E5-4, D54):** `Rank` is the issue's position across the whole project, shared by the board and the backlog. It is a fractional string of 1 to 64 characters from the alphabet `0-9a-z` that does not end in `0`, compared byte by byte; each column shows its issues by rank. Reordering emits `IssueRanked`, which does not go into the history; if the status also changes, `IssueTransitioned` is emitted. A new issue goes to the end of the project. **Backlog (E6-4, D57):** the backlog view orders by the same `Rank`; it only orders stories, tasks and bugs (`IssueType::is_planned`; an epic or a subtask answers `NotInPlan`). `Issue::reorder_in_plan` plans the change with scope `NeighbourScope::Plan`, in which the neighbour must be a story, a task or a bug in the same sprint as the issue (or, like it, in none) in any status, whereas on the board (`NeighbourScope::Column`) it must be in the target status. Ordering in the backlog does not change the status or the revision and emits `IssueRanked`.
  - **Sprint (E6-2, D55):** a story, a task or a bug can be in a planned or active sprint of its project, or in none (the backlog). `issues` stores only its `SprintId` and asks `planning` through the `PlanningSprint` port whether the sprint it is going to belongs to the project and is not closed. An epic does not take a sprint (`EpicWithSprint`) and a subtask does not have one of its own (`SubtaskWithSprint`); `Issue::check_sprint` checks this before asking `planning`. Changing it emits `IssueFieldChanged` with the field `sprint`.
  - **Edit (E4-2):** `Issue::edit` changes the title, description, assignee, priority, points, epic, sprint (D55), labels and start and due dates, checking the hierarchy and title rules again. A new assignee must be able to write in the project, while the one it already had is kept; an epic does not take points; labels are up to 10, 1 to 32 characters, with no commas and no case-insensitive duplicates, and are stored sorted; the start cannot be after the due date. An edit that changes nothing does not increment the revision or emit events; an edit that changes something increments the revision only once, whatever fields it changes, and each field that changes emits an `IssueFieldChanged` with its before and after values, except the description, whose event says it changed without carrying the text (D45). The save requires the revision the edit started from and rejects whoever arrives late (“changed in the meantime”). Creating and editing also look, within their transaction, at the copy `issues` keeps of who can write in each project, and reject the actor or the assignee if it already knows they cannot (D46).
  - **Blockers (E4-9, D78):** an issue may be blocked by others of its project (`Blockers`), up to 20, never by itself nor in a circle (`waits_in_circle`). It is one more field of the edit, `blocked_by`, and only informs: it does not prevent changing the status. Deleting an issue removes its blockers in both directions.
- **`Comment`** — written by a project member on an issue (E4-4, D49). Its body is Markdown and stored exactly as written, without trimming; one with only spaces or line breaks counts as empty and is not saved, and its maximum length is 10,000 characters (characters, not bytes). The author is whoever comments (`AccountId`) and is not chosen; the identifier is a UUID v7 generated by the application and the creation date is in UTC. Commenting does not change the issue: neither its revision nor its last update. `@name` is stored and shown as text; whom it mentions is resolved by the notifications plugin (D72). Comments cannot be edited or deleted. Whoever can write in the project (`WriteIssues`) comments, and whoever can view it (`ViewProject`) sees them, read-only members included. They are read from oldest to newest.
- **`Watcher`** — an account's preference to watch an issue (E4-7, D50), with a UTC `since`. There is at most one per issue-account pair; watching and unwatching require `ViewProject`, which read-only members also have. The operations are idempotent and do not change the `Issue`'s revision or last update; a real change emits `IssueWatched` or `IssueUnwatched`. Automatic watching on creating, being assigned or commenting belongs to the notifications plugin (D72), not to E4-7.
- **`Worklog`** — positive duration, with start date and author.
- **`Attachment`** — a file of the issue (E4-6, D82): who attached it, its name, what it is, its size and when. What it is comes from its content (`FileKind`: one of the four images with a preview, or any other). A file weighs at most 10 MiB and is never empty, its name has at most 255 characters and none that hides or reverses it, and an issue has at most 20; those of an organization weigh together at most what the server allows. Its content is stored and read apart.
- Deletion is logical: the issue stops being visible, but its key is not reused and the history is kept. Its subtasks go with it, each with its own `IssueDeleted`, if the rules of the project allow it and there are no more than whoever deletes accepted to lose (E2-6, D86); the children of an epic prevent deleting it.

### planning

- **`Sprint` (E6-1, E6-2, E6-3)** — belongs to an organization and a project; it has a `SprintId` (UUID v7), name, optional goal, optional civil start and end dates, state, revision and UTC creation and update timestamps. It is created as `Planned`; the name is trimmed and requires 1 to 64 characters, the goal is trimmed (empty equals `None`) and allows up to 1000 characters, and if there are both dates the start cannot be after the end. The name is not unique in the project. Creating, editing and starting require `ManagePlanning`; listing requires `ViewProject`, which `ReadOnly` also has. Editing replaces name, goal and dates, requires the revision that was read, and does not change the revision or emit an event if no field changes; an `Active` sprint cannot be left without either of its two dates. A `Closed` sprint cannot be edited or started. `Sprint::start` only accepts `Planned`, requires start and end, increments the revision and moves it to `Active`, without comparing the dates with the current day. There can only be one active sprint per project, unless its rules allow several (`ProjectRules`, E2-6, D86): `planning` asks for them on each start, and turning the rule off closes none. `SprintCreated` and `SprintEdited` carry `event_id`, `organization_id`, `project_id`, `sprint_id`, `account_id` and `occurred_at`, plus the name and the dates; `SprintEdited` includes the resulting revision. `SprintStarted` also carries the revision, the name and both dates. None includes the goal. **Close (E6-3, D56):** `Sprint::close` only accepts `Active` (`SprintNotActive`, `SprintClosed`), increments the revision, moves it to `Closed` and emits `SprintClosed` with `move_to`: the planned sprint of the same project that unfinished issues go to, or none for the backlog. `planning` does not touch issues: `issues` reacts to `SprintClosed`, records the sprint as closed and, in the same transaction, moves the issues that are in it and not in a done-category status (finished ones stay); from then on no issue enters that sprint. If the target was already recorded as closed, the pending work goes to the backlog. What it committed to and completed, for the velocity, is worked out by the reports (E10-1, D97); the sprint does not keep it.
- **`Version` (E7-1, D84)** — belongs to an organization and a project; it has a `VersionId` (UUID v7), a name of 1 to 64 characters, unique in the project without telling apart upper and lower case, an optional description of up to 1000 characters, an optional expected date, state, revision, the moment it was released if it was, and UTC creation and update timestamps. `Unreleased → Released`, and a released one is neither edited nor released again. Creating, editing and releasing require `ManagePlanning`; listing requires `ViewProject`. If the rules of the project prevent releasing with open issues, `planning` asks `issues` whether the version has any (E2-6, D86). An issue has at most one version; a subtask has none of its own: it goes in that of its parent. `VersionReleased` carries `move_to`, another unreleased version of the project or none: `issues` reacts by recording the version as released and moving there, in the same transaction, the issues not in a done-category status. The notes are generated from the version's issues, grouped by type (E7-2).
- **Backlog** — ordered by `Rank`. The roadmap is a view of the epics with their dates and progress: the timeline (E7-3, D77), which also shows their issues and the sprints. It keeps nothing of its own: an issue without dates is drawn on those of its sprint and, failing that, on the days its children take, and moving its bar gives it its own dates as any edit does.

### search

- **`Query`** — a condition and an order over the issues of one project, as a canonical, language-independent tree (D87). Reading it checks its fields, operators and limits; running it, the names of the project. Whoever has `ViewProject` runs it.

  | Field (English / Spanish)                                                            | Admits                              |
  | ------------------------------------------------------------------------------------ | ----------------------------------- |
  | `key` / `clave`, `type` / `tipo`, `status` / `estado`, `group` / `grupo`, `reporter` / `creador` | `=` `!=` `IN`, sorting              |
  | `assignee` / `asignado`, `sprint`, `version` / `versión`, `parent` / `padre`         | the same and `IS EMPTY`             |
  | `label` / `etiqueta`                                                                 | `=` `!=` `IN`, `IS EMPTY`           |
  | `priority` / `prioridad`, `points` / `puntos`, `start` / `inicio`, `due` / `vencimiento` | `=` `!=` `IN`, `>` `>=` `<` `<=`, `IS EMPTY`, sorting |
  | `created` / `creada`, `updated` / `actualizada`                                      | the same without `IS EMPTY`         |
  | `title` / `título`                                                                   | `=` `!=` `IN`, `~` `!~`, sorting    |
  | `description` / `descripción`                                                        | `~` `!~`, `IS EMPTY`, sorting       |
  | `text` / `texto` (title or description)                                              | `~` `!~`                            |
  | `rank` / `orden`                                                                     | sorting                             |

  The conditions are joined with `AND` / `Y`, `OR` / `O`, `NOT` / `NO` and parentheses, `AND` before `OR`; the order is `ORDER BY` / `ORDENAR POR` with `DESC` where needed. `IN` / `EN` takes a list between parentheses and `IS EMPTY` / `ESTÁ VACÍO` is negated with `IS NOT EMPTY` / `NO ESTÁ VACÍO`. The functions are `currentUser()` / `yo()`, `activeSprint()` / `sprintActivo()` and `today()` / `hoy()`, with `+ 7d` or `- 2w` (`2s` in Spanish). A value with spaces goes between quotes.
- **`SavedFilter`** — a query with a name and the columns of the list, private or shared with the project. A private one only exists for its owner. At most 100 for each person and project.
- **Bulk changes** — they belong to `issues`: they apply the same use case as the individual change, issue by issue, and return what failed (D88).
- **CSV** — the issues of a query are exported; importing a file only creates issues, through the use cases of `issues`. Values are mapped to existing statuses, types, accounts, open sprints and unreleased versions, and what has no match is left out and told; creating new statuses during the import requires `ConfigureProject` (D89).

### plugins

- **`PluginChoice`** — one per organization: what it uses Ceiba for (`WorkspaceUse`: `Personal` or `Team`) and the plugins it chose (`Selection`), with its revision (E11-4, D71). An organization that never answered has none.
- **`Selection`** — a plugin that needs another is only chosen with it (email needs notifications), and those for teams are not chosen for personal use.
- **`InstalledPlugins`** — those the installation carries, decided by whoever runs the server (E11-1, D79). One that is not installed cannot be chosen and works for nobody, whatever was chosen.
- **`ProjectPlugin`** — a plugin of the organization in one of its projects, on or off (E11-3, D80). All start on; the admin of the project turns them. Email does not go by project.
- **The data of a plugin** outlives turning it off, and is erased only on request and only if it is not in use (E11-2).
- **`Plugin`** — the catalogue: `Notifications`, `Email`, `GitHub`, `Mcp` and `Ai`. Whether it is ready depends on the version, not on the choice.

### notifications

The first plugin, in `crates/plugins/notifications`, not a module of the core (D69, D72). It only works for the organization that chose it.

- **`Notification`** — tells one person about one event, with its `Reason`: `Assigned`, `Mentioned`, `Commented` or `StatusChanged`. At most one per person and event; a mention wins. It keeps the title of the issue and the name of who did it as they were.
- **Audience** — the watchers, the assignee and those mentioned (`@username`), except whoever did it and whoever cannot see the project.
- **Watching by itself** — the creator, the assignee and whoever comments start watching the issue (E4-7); a mention does not.
- Notifications and marking them as read emit no domain event: they come from one, and reading is private to each person.
- The bell is the built-in channel. Email is a channel provided by a plugin and is only used if the account has an email address.

### mcp

The second plugin, in `crates/plugins/mcp` (E14-7, D73): the door through which a person's assistant enters with an `AccessToken`. It keeps nothing.

- **Tool** — something the assistant can ask for, with its permission: reading or changing. Each one is a use case of Ceiba with the permissions of the person; none deletes.
- With a `Read` token only the reading tools exist.

### github

The third plugin, in `crates/plugins/github` (E12-1 to E12-3, D74). It only reads from GitHub.

- **`Repository`** — one of GitHub connected with a project, by its `RepositoryName` (`owner/name`). At most 10 per project. It keeps when it was last synced and, if it failed, its `Problem`.
- **`Link`** — a pull request, branch or commit that names an issue by its key. A pull request has its state, its checks and its review.

### email

The fourth plugin, in `crates/plugins/email` (E15-1 to E15-3, D75): the notifications nobody read in the bell in time, by email.

- **`News`** — one of those notifications, as an email tells it. **`Message`** — the email with all those of a person in an organization.
- **`Preference`** — whether a person wants the emails of an organization and in which language. At first they do, in Spanish. Changing it emits no domain event: it is private to them.

### ai

The fifth plugin, in `crates/plugins/ai` (E14-1 to E14-4, E14-8, D76, D81): asking an artificial intelligence about a project.

- **`Connection`** — the provider an organization is connected with: its sealed key and the `Model` that answers: the `Provider` (`claude`, `openai`, `gemini`, `deepseek`) and its `ModelTier` (`best`, `balanced`, `fast`). One per organization at most. Connecting it, changing it and disconnecting it emit `AiConnected` and `AiDisconnected`.
- **`Conversation`** — what was said, which begins and ends with the person. It is not stored.
- **`Idea`** — an issue the model proposes, never a subtask. It is not an `Issue` until a person creates it.

### insights

- **`Activity`** (E10-2, D96) — an entry of the project activity: who did what and when. What happened is a `Happening`, with the names things had then.
- The project activity and the issue history are views of the same `ChangeEvent` stream. The E4-7 history includes only `IssueCreated`, `IssueFieldChanged`, `IssueTransitioned` and `CommentAdded`; it excludes `IssueRanked`, the `IssueWatched`/`IssueUnwatched` preferences and `IssueDeleted` (a deleted issue is not visible). The activity adds what happened to the project, its members, its workflow, its sprints and its versions; of a deleted issue it only tells its deletion, and it leaves out what only the admins may see.
- **`Reports`** (E10-1, D97) — how a project is going, computed from those events and never stored; that is why every change of status, points and sprint is recorded with its date. It has the `Burndown` of a sprint (what is left of it each time that changes), the `SprintVelocity` of the last ten closed sprints (what each one committed to when it started and what was done when it was closed) and the `Distribution` of the issues by status, by assignee and by type.
- In a sprint count what is planned in it (stories, tasks and bugs), in issues and in points. An issue is done if its status belongs to the `Done` group at that moment.

### automation

- **`AutomationRule`** — belongs to a project; trigger, conditions and actions. It disables itself if it depends on an uninstalled plugin. See [architecture.md](architecture.md).

## Class diagram

```mermaid
classDiagram
  direction TB
  class Account {
    +AccountId id
    +Username username
    +Email email
    +AccountKind kind
    +bool active
    +Timestamp createdAt
    +Timestamp updatedAt
    +changePassword()
    +deactivate()
    +reactivate()
  }
  class Organization {
    +OrganizationId id
    +OrganizationName name
    +TeamCode teamCode
    +found()$
    +admitWithCode()
  }
  class OrganizationMember {
    +OrganizationRole role
    +int revision
    +restore()$
  }
  class OwnershipTransfer {
    +AccountId offeredBy
    +AccountId recipient
    +Timestamp expiresAt
    +offer()$
    +accept()
    +reject()
    +cancel()
  }
  class OrganizationRole {
    <<enumeration>>
    Owner
    Admin
    Member
    +allows(action) bool
  }
  class Session {
    +expiresAt
    +revoke()
  }
  class KnownDevice {
    +lastUsedAt
    +registerAttempt()
  }
  class ApiToken {
    +scopes
    +revoke()
  }
  class Project {
    +ProjectId id
    +ProjectKey key
    +ProjectCode code
    +ProjectRules rules
    +rename()
    +changeKey()
    +changeRules()
    +regenerateCode()
    +joinWithCode()
  }
  class Membership {
    +Role role
    +can(action) bool
  }
  class Workflow {
    +StatusId defaultDone
    +addStatus()
    +beginRemoval()
    +completeRemoval()
    +cancelRemoval()
  }
  class Status {
    +name
    +StatusCategory category
    +Option~int~ retiringSince
  }
  class Board {
    +BoardMode mode
    +switchMode()
  }
  class BoardColumn {
    +name
    +Option~int~ wipLimit
    +isOverLimit(count) bool
  }
  class Issue {
    +IssueKey key
    +IssueType type
    +Priority priority
    +Option~int~ storyPoints
    +Rank rank
    +int revision
    +transitionTo(status)
    +assign(account)
    +moveToSprint(sprint)
    +setParent(issue)
    +delete()
  }
  class Comment {
    +CommentId id
    +AccountId author
    +Markdown body
    +Timestamp createdAt
    +write()$
  }
  class Watcher {
    +IssueId issueId
    +AccountId accountId
    +Timestamp since
    +watch()$
  }
  class Worklog {
    +Duration spent
    +startedAt
  }
  class Attachment {
    +fileName
    +FileKind kind
    +size
  }
  class Sprint {
    +SprintId id
    +OrganizationId organizationId
    +ProjectId projectId
    +SprintName name
    +Option~SprintGoal~ goal
    +Option~SprintDate~ startDate
    +Option~SprintDate~ endDate
    +SprintState state
    +int revision
    +Timestamp createdAt
    +Timestamp updatedAt
    +create()$
    +edit()
    +start()
    +close(moveTo)
  }
  class SprintState {
    <<enumeration>>
    Planned
    Active
    Closed
  }
  class SprintEvent {
    <<enumeration>>
    SprintCreated
    SprintEdited
    SprintStarted
    SprintClosed
  }
  class Version {
    +VersionId id
    +VersionName name
    +VersionDescription description
    +Date releaseDate
    +VersionState state
    +int revision
    +Timestamp releasedAt
    +create()$
    +edit()
    +release(moveTo)
    +notes()
  }
  class ChangeEvent {
    +actor
    +kind
    +field
    +oldValue
    +newValue
    +occurredAt
  }
  class Notification {
    +reason
    +readAt
    +markRead()
  }
  class SavedFilter {
    +Query query
    +bool shared
  }
  class AutomationRule {
    +Trigger trigger
    +conditions
    +actions
    +bool enabled
  }
  class Plugin {
    <<interface>>
    +manifest()
    +install()
    +uninstall()
    +register(registry)
  }
  class Role {
    <<enumeration>>
    Admin
    Member
    ReadOnly
  }
  class StatusCategory {
    <<enumeration>>
    ToDo
    InProgress
    Done
  }
  class IssueType {
    <<enumeration>>
    Epic
    Story
    Task
    Bug
    Subtask
  }
  Account "1" --> "*" Session
  Account "1" --> "*" KnownDevice
  Account "1" --> "*" ApiToken
  Account "1" --> "*" Membership
  Organization "1" *-- "1..*" OrganizationMember
  Account "1" --> "*" OrganizationMember
  Organization "1" --> "0..1" OwnershipTransfer
  Organization "1" --> "*" Project
  OrganizationMember --> OrganizationRole
  Project "1" *-- "1..*" Membership
  Project "1" *-- "1" Workflow
  Project "1" *-- "1" Board
  Workflow "1" *-- "3..*" Status
  Board "1" *-- "1..*" BoardColumn
  BoardColumn "1" --> "1..*" Status
  Project "1" --> "*" Issue
  Project "1" --> "*" Sprint
  Project "1" --> "*" Version
  Project "1" --> "*" AutomationRule
  Issue "*" --> "1" Status
  Issue "*" --> "0..1" Issue : parent
  Issue "*" --> "0..20" Issue : blocked by
  Issue "*" --> "0..1" Sprint
  Issue "*" --> "0..1" Version
  Issue "1" *-- "*" Comment
  Account "1" --> "*" Comment : writes
  Issue "1" --> "*" Watcher
  Account "1" --> "*" Watcher : watches
  Issue "1" *-- "*" Worklog
  Issue "1" *-- "*" Attachment
  Issue "1" --> "*" ChangeEvent
  ChangeEvent "1" --> "*" Notification
  Account "1" --> "*" SavedFilter
  Membership --> Role
  Sprint --> SprintState
  Sprint --> SprintEvent : emits
  Status --> StatusCategory
  Issue --> IssueType
```

## Main domain events

`AccountRegistered`, `OrganizationFounded`, `OrganizationRenamed`, `TeamCodeRegenerated`, `MemberJoinedOrganization`, `MemberExpelled`, `MemberReadmitted`, `MemberLeft`, `OrganizationRoleChanged`, `OwnershipTransferOffered`, `OwnershipTransferCancelled`, `OwnershipTransferRejected`, `OwnershipTransferred`, `PasswordChanged`, `PasswordResetIssued`, `PasswordResetCompleted`, `AccountDeactivated`, `AccountReactivated`, `SessionStarted`, `SessionRenewed`, `SessionRevoked`, `AccessTokenCreated`, `AccessTokenRevoked`, `KnownDeviceAdded`, `KnownDeviceForgotten`, `ProjectCreated`, `ProjectEdited`, `ProjectRulesChanged`, `ProjectDeleted`, `PluginsChosen`, `PluginDataErased`, `ProjectPluginTurned`, `GitHubRepositoryConnected`, `GitHubRepositoryDisconnected`, `AiConnected`, `AiDisconnected`, `MemberAdded`, `MemberRoleChanged`, `MemberRemoved`, `ProjectCodeRegenerated`, `IssueCreated`, `IssueFieldChanged`, `IssueTransitioned`, `IssueRanked`, `IssueDeleted`, `CommentAdded`, `AttachmentAdded`, `AttachmentRemoved`, `IssueWatched`, `IssueUnwatched`, `WorklogAdded`, `AttachmentAdded`, `SprintCreated`, `SprintEdited`, `SprintStarted`, `SprintClosed`, `VersionCreated`, `VersionEdited`, `VersionReleased`, `FilterSaved`, `FilterEdited`, `FilterDeleted`.

Project events carry actor, project, timestamp and, where applicable, the issue. `IssueCreated` also carries the organization, the issue's number and key, its type, its title, the initial status and the parent if it has one, but not the description (D40); its actor (`account_id`) is whoever created it and becomes the reporter. `ProjectCreated` also carries the organization, the key, the name, the template and the language it was created in (D37); its actor (`account_id`) is whoever created it and becomes admin. `ProjectEdited` carries the previous key and the new key, name and description, with the actor in `edited_by`; `ProjectDeleted`, the organization, the key and the name it had, with the actor in `deleted_by` (D68). `ProjectRulesChanged` carries the three rules as they are now, with the actor in `changed_by` (D86). In `MemberAdded`, `MemberRoleChanged` and `MemberRemoved`, `account_id` is the affected account and the actor goes in `added_by`, `changed_by` or `removed_by`, as in `MemberExpelled`; the first two also carry the role. `MemberRoleChanged` is emitted by an admin who changes a member's role (E3-2), or by the owner succession. When they are caused by an expulsion from the organization, their actor is whoever expelled (D25); by a departure, whoever left (D109). Identity events refer to an account: they carry `account_id` and timestamp, and carry no project; those that happen within an organization (`OrganizationFounded`, `TeamCodeRegenerated`, `MemberJoinedOrganization`, `MemberExpelled`, `MemberReadmitted`, `MemberLeft`, `PasswordResetIssued`) also carry `organization_id`. None carries the team code, neither the previous nor the new one. In `TeamCodeRegenerated`, `account_id` is whoever regenerated it. `CommentAdded` also carries the comment's identifier, but not its body (D49). `AttachmentAdded` and `AttachmentRemoved` carry the file's identifier and its name (D82). `IssueWatched` and `IssueUnwatched` carry the organization, the project, the issue and the account changing its preference; this does not belong to the issue's change history (D50). `SprintCreated` and `SprintEdited` carry `event_id`, `organization_id`, `project_id`, `sprint_id`, `name`, `start_date`, `end_date`, `account_id` and `occurred_at`; `SprintEdited` also carries `revision`. `SprintStarted` carries those fields and the resulting revision. `SprintClosed` also carries the revision, the name and `move_to` (D56). `VersionCreated`, `VersionEdited` and `VersionReleased` carry the same identifiers, the name and, the first two, the expected date; the last two, the revision, and `VersionReleased` its `move_to`; none carries the description (D84). None includes the goal (E6-1, E6-2, E6-3, D52, D53, D56). They are consumed by notifications, activity and reports, automation, real time and plugins.

## To be defined

- Specific scopes of the tokens of service accounts.
- Contract of the public API and of outgoing webhooks for the Ceiba suite and third parties (E16-2, E16-3).
