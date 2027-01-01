English · [Español](user-stories.es.md)

# User stories

Working copy of the user stories. This English file is a translation of the Spanish working copy, [user-stories.es.md](user-stories.es.md). **The source of truth is Notion** (in Spanish): the [Historias de Usuario](https://app.notion.com/p/4104345fddd98036971fda297db1437b) page, inside “Jira Open Source”. If the two differ, Notion wins: update this file in the same change in which you notice it.

Last synced with Notion: December 24, 2026.

- Always cite the story ID (`E4-3`) in branches, commits, pull requests and scenarios.
- The “Done” column marks the stories merged into `develop` with all their scenarios green.
- How each story is worked on (BDD, branches, commits): [CONTRIBUTING.md](../CONTRIBUTING.md) and decision D16 in [decisions.md](decisions.md).
- The “Sprint” column says in which MVP sprint each story is done (decision D23). “partial” means that only part of it goes into that sprint, and the rest is left for after the MVP. “—” means the story is not in the MVP.

## MVP and sprints

The MVP includes the team's full journey on the server from the browser (S1–S6) and local desktop mode (S7). Each sprint has a goal and lasts one week; if it finishes early, the next one starts.

| Sprint | Goal                      | Stories                                                                       | Technical tasks and parts left out                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| ------ | ------------------------- | ----------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1     | Accounts and organization | E1-1 to E1-7 (done)                                                           | —                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| S2     | Projects and permissions  | E1-8, E2-1, E2-2, E3-1, E3-2, E3-3 (done)                                     | `projects` module. In E2-1, only the Scrum template; its default statuses are created by `workflow` from it in S4 (D24). Kanban and bug tracking come after the MVP.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| S3     | Server and base web       | E13-3 (start; parts 1, 2 and 3 done), E3-5 (done), E13-5 (done), E1-11 (done) | E13-3 is done in three parts (D27): **1)** server with PostgreSQL and the accounts API (E1), with the sign-in limits (E1-11, D28); **2)** the kernel's event bus, durable delivery of events, the projects API (E2, E3), and removing once from their projects anyone who was already expelled (D25); **3)** web interface with the E1 and E2 screens, closed with D36. E3-5 (joining a project with its code) goes before part 3, because the empty state of My projects offers it (D33). Then E13-5: Spanish and English. The interface library is Leptos in CSR mode (D31). The modules that use `CheckProjectPermission` (S4) decide how they tie their saving to it (D26); the HTTP adapter does not use it (D27). |
| S4     | Issues and statuses       | E5-1, E4-1, E4-2, E4-3, E4-8 (done)                                           | `issues` and `workflow` modules, with their screens. In E4-2 all fields are edited except the sprint, which comes in S5, and the version, which is left out of the MVP.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| S5     | Collaboration and sprints | E4-4, E4-7, E6-1, E6-2, E6-3 (done)                                           | `planning` module, with the sprint field of E4-2. E4-4 includes formatted comments. Mentions come with notifications (E9).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| S6     | Board and backlog         | E5-4, E6-4, E13-3 (closing) (done)                                            | E6-4 includes ordering the backlog. The epics panel came in S19 (D95). When this sprint closes, the server MVP is complete. E13-3 closes with the MVP journey tested end to end, in the API and in the browser (D58).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| S7     | Local mode                | E13-1 (done)                                                                        | Desktop with Tauri 2 on SQLite, with the same screens. The desktop runs the server's API inside, reached through a Tauri custom protocol, with a local account that does not sign in (D63). Six parts: the local account, the local mode of the HTTP adapter, the shared wiring, `apps/desktop`, the interface in local mode, and the closing journey and measurements. It closes with the walk-through by hand on macOS; those on Linux and Windows are pending before distribution, together with measuring the cold start after restarting the system (D63). The protocol diagnostic page (`apps/desktop/probe`) was removed when E13-1 closed. The connected desktop (E13-2) and uploading a local project (E2-5) stay out of the MVP.                              |

The complete MVP (S1–S7) was released as version [v0.1.0](https://github.com/Jleonel18/Ceiba-Work/releases/tag/v0.1.0) on December 15, 2026, deployed on the server from `main`. The desktop has no published installers yet: GitHub Actions already builds and tests them on the three systems (E13-6, D92). Before distributing it, the walk-throughs by hand on Linux and Windows, signing the macOS and Windows apps and measuring the cold start after a restart are still pending (D63).

After the MVP: the stories marked “—”, the parts left out, and epic E19 (logs and errors).

**S8 · Logs and errors**, the first sprint after the MVP (D64): E19-1, E19-2, E19-3 and E19-4 (done), with errors in the RFC 9457 format and logs with `tracing`; E19-4 entered because time was left (D65): JSON logs, metrics and health.

**S9 · What daily use needs** (D68): E2-3, E2-4 and E13-4 (done): change and delete a project, daily backups that can be restored, and HTTPS with a server that starts again by itself. The desktop has its own backups (D70).

**S10 · Plugins, little by little** (D71): E11-4 (done): the questions to begin and the page «Plugins». E9-1 and E9-2 (done): the notifications plugin (D72), also of the attached files. E1-12 and E14-7 (done): connecting an AI assistant over MCP, with personal tokens (D73). E12-1, E12-2 and E12-3 (done): the GitHub plugin (D74). E15-1, E15-2 and E15-3 (done): the email plugin (D75). E14-1 to E14-4 (done): the AI plugin (D76). Then the rest of the plugins, one by one.

**S11 · The project in time** (D77): E7-3 (done): the timeline, a tab of the core that needs no plugin, with the epics, their issues and the sprints over the days. And E4-9 (done, D78): which issues block another, with arrows between their bars.

**S12 · Managing the plugins** (D79): E11-1 and E11-2 (done): the plugins the server carries, and erasing what one that is off had stored. And E11-3 (done, D80): the plugins each project uses. E14-8 (done, D81): choosing the provider of the AI.

**S13 · What an issue holds**: E4-6 (done, D82): files attached to an issue, with a preview of the images.

**S14 · Starting with what the work needs**: E2-7 (done, D83): the Kanban and bug tracking templates, besides Scrum.

**S15 · What each version delivers**: E7-1 (done, D84): the versions of a project, the one of each issue, and releasing them. And E7-2 (done, D85): the notes of each version, derived from its issues.

**S16 · The rules of each project**: E2-6 (done, D86): several sprints at once, what happens to the subtasks of a deleted issue, and releasing with open issues.

**S17 · Finding and changing in bulk**: E8-1, E8-2 and E8-3 (done, D87): searching with a query language, saved filters and the list with its columns. E8-4 (done, D88): changing or deleting many issues at once. And E8-5 (done, D89): exporting and importing CSV.

**S18 · Installing the desktop and downloading its plugins**: first E13-6 (started, D92), which creates the place everything is downloaded from, and then E11-5 to E11-9 (done, D93). The desktop application stops carrying the plugins that are not used: they are downloaded from the "Plugins" page. The server stays the same, and other people's plugins are left for later.

**S19 · Seeing how the project goes**: the epics panel missing from E6-4 (done, D95), E10-2 (the activity of the project; done, D96) and E10-1 (burndown, velocity and distribution; done, D97).

**S20 · The board of each team**: E5-5 (done, D98): several statuses in one column, with its own name. And E5-2 (done, D99): a limit of issues per column, marked when it is exceeded. And E5-3 (done, D100): a sprint board or a continuous one.

**S21 · Who runs the organization**: E18-4 (done, D101): the owner and the admins appoint and remove admins. And E18-5 (done, D102): the owner transfers the ownership to another member, who accepts it. And E1-10 (done, D103): each person deactivates and reactivates their own account. And E3-4 (done, D104): the owner and the admins see every project and become an admin of any of them.

**S22 · Several organizations**: E18-2 (done, D105): each person joins other organizations of the server with their team code. And E18-3 (done, D106): they switch from one to another in their menu, and a link leads to the organization of its project. And E18-1 (done, D107): they create their own. And E18-8 (done, D108): the owner or an admin changes its name. And E18-9 (done, D109): each person leaves one on their own. And E9-3 (done, D110): their menu says how many unread notifications they have in each one.

Roles: the **server** only hosts the system and has no roles in the application; hosting matters (HTTPS, backups, installed plug-ins, email service) are handled by **whoever runs the server**. In each organization there are the **owner**, **admins** and **organization members**; in each project, **project admins**, **members** and **read-only** users. “User” is anyone with an account. “System” is used for automatic rules.

## Core

### E1 · Accounts

| ID    | Sprint | Story                                                                                                                                                                                                                                                                                                                                                                                                      | Done |
| ----- | ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E1-1  | S1     | As the **first person** on a new server, I want to create my account with a username, email and password, and my organization with its name, and become its owner.                                                                                                                                                                                                                                         | ✅   |
| E1-2  | S1     | As a **team member**, I want to sign up with an organization's team code and my email, and join it as a member, so that not just anyone gets in; the owner and admins can see the code to share it.                                                                                                                                                                                                        | ✅   |
| E1-3  | S1     | As a **user**, I want to sign in with my username, have the session last 30 days, and see and sign out of my sessions on each device.                                                                                                                                                                                                                                                                      | ✅   |
| E1-4  | S1     | As a **user**, I want to change my password by entering the current one, and have my other sessions signed out.                                                                                                                                                                                                                                                                                            | ✅   |
| E1-5  | S1     | As an **organization member**, I want to see who belongs to it; each person's email is seen only by that person, the owner and the admins.                                                                                                                                                                                                                                                                 | ✅   |
| E1-6  | S1     | As the **organization's owner or an admin**, I want to generate a one-time code so that a member who forgot their password can choose a new one, without my ever learning it; only if that person does not belong to another organization and is not the owner of any.                                                                                                                                     | ✅   |
| E1-7  | S1     | As the **organization's owner or an admin**, I want to expel a member and be able to readmit them, without deleting their history.                                                                                                                                                                                                                                                                         | ✅   |
| E1-8  | S2     | As the **organization's owner or an admin**, I want to regenerate the team code.                                                                                                                                                                                                                                                                                                                           | ✅   |
| E1-9  | —      | (Last of E1, once the public API exists) As the **organization's owner or an admin**, I want to create service accounts with API tokens so that agents and external applications can enter my organization with limited permissions. It belongs to the core because it is authentication; the agents and applications that use the token are plug-ins (E14-5, E16).                                        |      |
| E1-10 | S21    | As a **user**, I want to deactivate my own account across the whole server and be able to reactivate it with my username and password; if I am the owner of an organization, I first have to transfer ownership.                                                                                                                                                                                           | ✅   |
| E1-11 | S3     | As the **system**, I want to limit sign-in attempts —per account, with waits that grow after 5 failures in a row, and per source address— and how many passwords are checked at once, so that nobody guesses passwords by brute force or brings the server down; and so that someone who already signed in from a device can keep signing in from it even if someone fails on purpose with their username. | ✅   |
| E1-12 | S10    | As a **member**, I want to create personal tokens that only let see or also change, and to revoke them, so that an application acts as me without my password.                                                                                                                                                                                                                                             | ✅  |

### E2 · Projects

| ID   | Sprint       | Story                                                                                                                                                                                      | Done |
| ---- | ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---- |
| E2-1 | S2 · partial | As an **organization member**, I want to create a project in it from a template (Scrum, Kanban or bug tracking) and become its admin.                                                      | ✅   |
| E2-2 | S2           | As a **user**, I want to see my projects and switch from one to another.                                                                                                                   | ✅   |
| E2-3 | S9           | As a **project admin**, I want to delete a project.                                                                                                                                        | ✅   |
| E2-4 | S9           | As a **project admin**, I want to change the project's name, key and description, and have the old keys keep working as aliases.                                                           | ✅   |
| E2-5 | —            | As an **organization member**, I want to upload to it a project I had in local mode and become its admin.                                                                                  |      |
| E2-6 | S16          | As a **project admin**, I want to decide the project's rules: parallel sprints, what happens to subtasks when an issue is deleted, and whether a version can be released with open issues. | ✅   |
| E2-7 | S14          | As an **organization member**, I want to create a project from the Kanban and bug tracking templates, besides Scrum, to start with the statuses that work needs. | ✅   |

### E3 · Members and permissions

| ID   | Sprint | Story                                                                                                                                                                          | Done |
| ---- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---- |
| E3-1 | S2     | As a **project admin**, I want to add and remove project members.                                                                                                              | ✅   |
| E3-2 | S2     | As a **project admin**, I want to give each person a role (admin, member or read-only).                                                                                        | ✅   |
| E3-3 | S2     | As the **system**, I want to reject the actions someone's role does not allow, and always keep at least one admin in each project and exactly one owner in each organization.  | ✅   |
| E3-4 | S21    | As the **organization's owner or an admin**, I want to be able to administer any project in my organization to rescue those left without an admin.                             | ✅    |
| E3-5 | S3     | As an **organization member**, I want to join one of its projects with the project code and become a member; the project admin can see the code to share it and regenerate it. | ✅   |

### E4 · Issues

| ID   | Sprint       | Story                                                                                                                   | Done |
| ---- | ------------ | ----------------------------------------------------------------------------------------------------------------------- | ---- |
| E4-1 | S4           | As a **member**, I want to create epics, stories, tasks, bugs and subtasks.                                             | ✅   |
| E4-2 | S4 · partial | As a **member**, I want to edit an issue's fields: assignee, priority, points, sprint, epic, version, labels and dates. | ✅   |
| E4-3 | S4           | As a **member**, I want to change an issue's status.                                                                    | ✅   |
| E4-4 | S5 · partial | As a **member**, I want to comment with formatting and mention people with @name.                                       | ✅   |
| E4-5 | —            | As a **member**, I want to log time worked.                                                                             |      |
| E4-6 | S13          | As a **member**, I want to attach files and see a preview of images.                                                    | ✅   |
| E4-7 | S5           | As a **member**, I want to watch an issue and see its change history.                                                   | ✅   |
| E4-8 | S4           | As a **member**, I want to delete an issue.                                                                             | ✅   |
| E4-9 | S11          | As a **member**, I want to say which issues block another, and see it on the board and on the timeline.                 | ✅   |

### E5 · Workflow and board

| ID   | Sprint | Story                                                                                                                                                                 | Done |
| ---- | ------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E5-1 | S4     | As a **project admin**, I want to define the workflow's statuses, each with its category (to do, in progress, done), and mark which one is the default “done” status. | ✅   |
| E5-2 | S20    | As a **project admin**, I want to set a limit of issues per column and have it marked in red when exceeded.                                                           | ✅    |
| E5-3 | S20    | As a **project admin**, I want to choose between a sprint board and continuous Kanban.                                                                                | ✅    |
| E5-4 | S6     | As a **member**, I want to drag cards to change their status and their order.                                                                                         | ✅   |
| E5-5 | S20    | As a **project admin**, I want to configure the board's columns and which statuses fall into each one.                                                                | ✅    |

### E6 · Backlog and sprints

| ID   | Sprint       | Story                                                                                                 | Done |
| ---- | ------------ | ----------------------------------------------------------------------------------------------------- | ---- |
| E6-1 | S5           | As a **member**, I want to create and edit sprints.                                                   | ✅   |
| E6-2 | S5           | As a **member**, I want to start a sprint.                                                            | ✅   |
| E6-3 | S5           | As a **member**, I want to close a sprint and move what is pending to another.                        | ✅   |
| E6-4 | S6 · partial | As a **member**, I want to order the backlog by dragging and see the epics panel with their progress. | ✅   |

### E7 · Versions and roadmap

| ID   | Sprint | Story                                                                      | Done |
| ---- | ------ | -------------------------------------------------------------------------- | ---- |
| E7-1 | S15      | As a **member**, I want to create, edit and release versions, and say in each issue which version it belongs to.              | ✅   |
| E7-2 | S15      | As a **member**, I want release notes to be generated automatically.       | ✅   |
| E7-3 | S11    | As a **member**, I want to see the epics on a roadmap with their progress. | ✅   |

### E8 · Search, lists and bulk data

| ID   | Sprint | Story                                                                                                                                 | Done |
| ---- | ------ | ------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E8-1 | S17    | As a **user**, I want to search with a JQL-like language, in Spanish or English, with ORDER BY.                                       | ✅   |
| E8-2 | S17    | As a **user**, I want to save filters and share them with the team.                                                                   | ✅   |
| E8-3 | S17    | As a **user**, I want a list view in which I can choose the columns.                                                                  | ✅   |
| E8-4 | S17    | As a **member**, I want to change or delete many issues at once.                                                                      | ✅   |
| E8-5 | S17    | As a **member**, I want to export and import CSV, including Jira's; statuses that don't exist can only be created by a project admin. | ✅   |

### E9 · Notifications

They will be the first plugin, together with the least of E11 (D69).

| ID   | Sprint | Story                                                                                                                                                       | Done |
| ---- | ------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E9-1 | S10    | As a **member**, I want a notification when I am assigned, mentioned or commented on, or when the status changes or something is attached on what I follow. | ✅   |
| E9-2 | S10    | As a **user**, I want to see the bell with unread notifications and mark them as read.                                                                      | ✅   |
| E9-3 | S22    | As a **user** who belongs to several organizations, I want to see in my menu how many unread notifications I have in each one, and a dot on my avatar if there are any in another, so that I find out without switching; the bell keeps showing only those of the one open. | ✅   |

### E10 · Reports and activity

| ID    | Sprint | Story                                                                                     | Done |
| ----- | ------ | ----------------------------------------------------------------------------------------- | ---- |
| E10-1 | S19    | As a **member**, I want to see the burndown, the velocity and the distribution of issues. | ✅   |
| E10-2 | S19    | As a **member**, I want a log of the project's activity.                                  | ✅   |

### E13 · Platform

| ID    | Sprint | Story                                                                                                                                      | Done |
| ----- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------ | ---- |
| E13-1 | S7     | As a **user without a server**, I want to work in local mode, with the data stored in a SQLite database on my computer.                    | ✅   |
| E13-2 | —      | As a **desktop user**, I want to connect to the team's server and see changes instantly, including my own before the server confirms them. |      |
| E13-3 | S3–S6  | As a **user**, I want to use the system from the browser, connected to the server.                                                         | ✅   |
| E13-4 | S9     | As **whoever runs the server**, I want HTTPS, automatic daily backups and the ability to trigger a manual backup.                          | ✅   |
| E13-5 | S3     | As a **user**, I want the interface in Spanish or English.                                                                                 | ✅   |
| E13-6 | S18    | As a **user without a server**, I want to install the desktop application on macOS, Windows or Linux with a signed installer, to use it without compiling it. |      |

### E17 · Automation

| ID    | Sprint | Story                                                                                                                                                             | Done |
| ----- | ------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E17-1 | —      | As a **project admin**, I want to create rules of the form “when X happens, if Y holds, do Z”, with triggers from the system itself and from the active plug-ins. |      |

### E18 · Organizations

| ID    | Sprint | Story                                                                                                                                                                                                                                                                                        | Done |
| ----- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E18-1 | S22    | As a **user**, I want to create my own organization and become its owner.                                                                                                                                                                                                                    | ✅    |
| E18-2 | S22    | As a **user**, I want to join another organization with its team code and enter it as a member.                                                                                                                                                                                              | ✅    |
| E18-3 | S22    | As a **user** who belongs to several organizations, I want to switch from one to another.                                                                                                                                                                                                    | ✅    |
| E18-4 | S21    | As the **organization's owner or an admin**, I want to appoint and remove admins.                                                                                                                                                                                                            | ✅    |
| E18-5 | S21    | As the **owner**, I want to transfer ownership of the organization to another active member, who must accept it; until then I remain the owner, and afterwards I become an admin. There is one transfer at a time, it expires after 7 days, I can cancel it and the recipient can reject it. | ✅    |
| E18-6 | —      | As the **owner**, I want to delete my organization.                                                                                                                                                                                                                                          |      |
| E18-7 | —      | As **whoever runs the server**, I want to enable open sign-up, so that anyone can create their account and their organization.                                                                                                                                                               |      |
| E18-8 | S22    | As the **organization's owner or an admin**, I want to change its name.                                                                                                                                                                                                                      | ✅    |
| E18-9 | S22    | As an **organization member**, I want to leave it on my own, keeping my account and the history of what I did; if I am its owner, I have to transfer the ownership first.                                                                                                                    | ✅    |
| E18-10 | —     | As a **user** who belongs to several organizations, I want each organization to have its own key, unique on the server, and to see and open each project with it (`NORTE/CEI`), so that I know which organization it is from when two have a project with the same key.                      |      |

### E19 · Logs and errors

| ID    | Sprint | Story                                                                                                                                                                                                                                                                            | Done |
| ----- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E19-1 | S8     | As **whoever runs the server**, I want structured logs with levels (error, warn, info, debug, trace), and to be able to change the overall level and each module's level without recompiling, to diagnose problems. Logs never include passwords, tokens, codes or emails.       | ✅   |
| E19-2 | S8     | As **whoever runs the server**, I want each request to carry an identifier that appears in all its logs and in the error response, to follow a failure from start to finish.                                                                                                     | ✅   |
| E19-3 | S8     | As a **user**, I want an error to tell me in my language whether I can fix it myself (invalid data, no permission, does not exist, someone changed it first) or whether it is a system failure. A system failure is shown without internal details and with a code to report it. | ✅   |
| E19-4 | S8     | As **whoever runs the server**, I want JSON logs, basic metrics (requests, response times, errors) and a health endpoint, to connect them to my monitoring tool and know when to scale.                                                                                          | ✅   |

## Integrations (plug-ins)

### E11 · Plug-ins

| ID    | Sprint | Story                                                                                                                                                                                                                  | Done |
| ----- | ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E11-1 | S12    | As **whoever runs the server** (or a user in local mode), I want to manage which plug-ins I will have installed on my system so that I don't install plug-ins I don't need and won't use.                              | ✅   |
| E11-2 | S12    | As **whoever runs the server** (or a user in local mode), I want to be able to uninstall any plug-in if I no longer see it as necessary for the scope of use of the application.                                       | ✅   |
| E11-3 | S12    | As a **project admin**, I want to enable and configure the installed plug-ins in my project.                                                                                                                           | ✅   |
| E11-4 | S10    | As **whoever installs or deploys Ceiba**, I want it to ask me at the beginning whether it is for me or for my team and which plug-ins I want, and to be able to change it later, so that I only carry what I will use. | ✅   |
| E11-5 | S18    | As a **desktop user**, I want to download from the "Plugins" page only the plug-ins I am going to use, so that the application does not carry the others.                                                              | ✅   |
| E11-6 | S18    | As a **desktop user**, I want only unaltered plug-ins published by Ceiba to be installed, so that nobody puts another program on my computer.                                                                          | ✅   |
| E11-7 | S18    | As a **desktop user**, I want to remove a downloaded plug-in from my computer and decide whether I keep its data, to get the space back.                                                                               | ✅   |
| E11-8 | S18    | As a **desktop user**, I want my plug-ins to keep working when I update the application, and everything else to work without a connection, so that I am not left halfway.                                              | ✅   |
| E11-9 | S18    | As a **desktop user**, I want the AI assistant to be downloaded separately too, so that I do not carry it if I do not use it.                                                                                          | ✅   |

### E12 · GitHub integration

| ID    | Sprint | Story                                                                                                                                  | Done |
| ----- | ------ | -------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E12-1 | S10    | As a **project admin**, I want to connect and disconnect repositories.                                                                 | ✅   |
| E12-2 | S10    | As a **member**, I want to see the branches, commits and PRs (with CI and approvals) linked to an issue by its key (`APP-12`).         | ✅   |
| E12-3 | S10    | As the **system**, I want to sync with GitHub every N minutes.                                                                         | ✅   |
| E12-4 | —      | As the **system**, I want to receive signed webhooks and apply them.                                                                   |      |
| E12-5 | —      | As a **member**, I want to use smart commits (`#done #comment #time`); `#done` moves the issue to the project's default “done” status. |      |
| E12-6 | —      | As a **project admin**, I want automation rules of the form “PR merged → move to Done”, created with the automation engine (E17).      |      |
| E12-7 | —      | As a **member**, I want to create a branch or a GitHub issue from an issue, import GitHub issues and link an existing GitHub issue.    |      |
| E12-8 | —      | As a **user**, I want to link my GitHub user to my account so that my smart commits are attributed to me and respect my permissions.   |      |

### E14 · Artificial intelligence

| ID    | Sprint | Story                                                                                                                                                                    | Done |
| ----- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---- |
| E14-1 | S10    | As a **member**, I want to use generative artificial intelligence to generate user stories more interactively.                                                           | ✅    |
| E14-2 | S10    | As the **organization's owner or an admin**, I want to connect an artificial intelligence provider with my organization's API key to integrate it into our issue system. | ✅    |
| E14-3 | S10    | As a **member**, I want the connected model to summarize projects and give ideas for generating user stories.                                                            | ✅    |
| E14-4 | S10    | As a **member**, I want a chat built into the application, connected to the AI model, to ask questions about the project.                                                | ✅    |
| E14-5 | —      | As an **external AI agent**, I want to sign in with a service account's token (E1-9) to have observability only of the assigned projects.                                |      |
| E14-6 | —      | (Future) As the **organization's owner or an admin**, I want to subscribe to Ceiba's AI service instead of bringing our own API key.                                     |      |
| E14-7 | S10    | As a **member**, I want to connect my AI assistant (such as Claude Code) over MCP so that it reads, creates, edits, moves and comments on issues with my permissions.    | ✅   |
| E14-8 | S12    | As the **organization's owner or an admin**, I want to choose the provider of the AI assistant (Claude, OpenAI, Gemini or DeepSeek) and connect the API key I already have there, to use the one that suits me best in price or capability. | ✅    |
| E14-9 | —      | As a **member**, I want my AI assistant to read over MCP my notifications of the organization of its token, each with its issue and its reason, without marking them as read, so that I can ask it what I have pending.                     |      |

### E15 · Email

| ID    | Sprint | Story                                                                                                                                     | Done |
| ----- | ------ | ----------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E15-1 | S10    | As **whoever runs the server**, I want to be able to connect an email service so I can notify users about the status of their activities. | ✅    |
| E15-2 | S10    | As a **user**, I want to receive notifications of my activities in the program by email.                                                  | ✅    |
| E15-3 | S10    | As a **user**, I want to be able to opt out of email notifications, because I don't see them as necessary for working in the application. | ✅    |

### E16 · Future plug-ins

| ID    | Sprint | Story                                                                                                                                                                                                                           | Done |
| ----- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| E16-1 | —      | As a **system developer**, I want to have a system decoupled enough to be able to add plug-ins as the business wants.                                                                                                           |      |
| E16-2 | —      | As a **system developer**, I want to be able to easily integrate this app with the other applications of the Ceiba suite (developer tools to be built in the future, in the style of the Atlassian suite) to have full control. |      |
| E16-3 | —      | As a **system developer**, I want to be able to integrate it with external applications not listed in these user stories so that the system can scale more easily.                                                              |      |
