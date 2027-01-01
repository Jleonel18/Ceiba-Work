---
name: Ceiba Work
description: Self-hosted project manager with the restraint of an Ulm product manual.
colors:
  orange: "#c24c1c"
  orange-ink: "#9a3a13"
  green: "#3f9a5b"
  signal: "#a3262a"
  ink: "#1b1b1a"
  ink-2: "#5c5c58"
  ink-3: "#646460"
  grey-dot: "#8a8a84"
  rule: "#d4d4ce"
  rule-soft: "#ecece8"
  body: "#e9e9e5"
  panel: "#f7f7f4"
  white: "#ffffff"
  dark: "#1b1b1a"
  dark-2: "#2a2a28"
  dark-ink: "#f2f2ee"
  dark-dim: "#a9a9a2"
typography:
  display:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "40px"
    fontWeight: 600
    lineHeight: 1.05
    letterSpacing: "-0.03em"
  body-lg:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 400
    lineHeight: 1.5
  body:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.5
  body-sm:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
  key:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 700
    letterSpacing: "0.04em"
  label:
    fontFamily: "Schibsted Grotesk, system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    letterSpacing: "0.09em"
rounded:
  sm: "6px"
  md: "8px"
  lg: "10px"
  xl: "12px"
  full: "9999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "20px"
  xl: "24px"
  2xl: "32px"
  3xl: "40px"
  4xl: "48px"
components:
  button-primary:
    backgroundColor: "{colors.orange}"
    textColor: "{colors.white}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "12px 20px"
  button-primary-large:
    backgroundColor: "{colors.orange}"
    textColor: "{colors.white}"
    typography: "{typography.body-lg}"
    rounded: "{rounded.lg}"
    height: "52px"
    width: "100%"
  input:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "0 14px"
    height: "50px"
  input-code:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "0 14px"
    height: "50px"
  input-search:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "0 14px"
    height: "44px"
  button-secondary:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "12px 20px"
  dialog:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.xl}"
  dialog-footer:
    backgroundColor: "{colors.panel}"
    padding: "16px 32px"
  notice:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink-2}"
    rounded: "{rounded.lg}"
    padding: "14px 16px"
  tab:
    textColor: "{colors.ink-2}"
    rounded: "{rounded.sm}"
    padding: "8px 14px"
  tab-active:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "8px 14px"
  filter:
    textColor: "{colors.ink-2}"
    rounded: "{rounded.sm}"
    padding: "8px 10px"
  filter-active:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    padding: "8px 10px"
  table:
    backgroundColor: "{colors.white}"
    rounded: "{rounded.xl}"
    padding: "0 24px"
  table-header:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink-3}"
    typography: "{typography.label}"
    height: "44px"
  table-row:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    height: "64px"
  top-bar:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink}"
    padding: "0 32px"
    height: "64px"
  role-dot-admin:
    backgroundColor: "{colors.orange}"
    rounded: "{rounded.full}"
    size: "10px"
  role-dot-member:
    backgroundColor: "{colors.green}"
    rounded: "{rounded.full}"
    size: "10px"
  role-dot-readonly:
    textColor: "{colors.grey-dot}"
    rounded: "{rounded.full}"
    size: "10px"
  brand-mark:
    backgroundColor: "{colors.ink}"
    rounded: "{rounded.full}"
    size: "26px"
---

English · [Español](DESIGN.es.md)

# Design System: Ceiba Work

## Overview

**Creative North Star: "The Manual de Ulm"**

Ceiba Work presents itself as the manual of a Braun appliance turned into a work tool: less, but better. The interface explains itself with small function labels in letter-spaced capitals and with one colored dot per state, just like the indicators on a piece of audio equipment. Every control earns its place; there is no ornament that does not say something.

The material is a matte light grey as the casing (body and panel), white work surfaces, near-black ink and fine one-pixel rules. The depth is that of an industrial object: softly rounded corners (6–12px) and short, soft shadows, never dramatic. A single burnt orange acts as the power button: it marks the primary action and the brand's dot, and nothing else competes with it. The density is that of a tool, not a brochure: 64px table rows, a grid with a fixed side rail, tabular figures.

The sign-in screen allows a dark, near-black field as its visual half: a ceiba tree drawn as a speaker grille (a dot field generated in code, not a raster image) with the sun as the only orange dot. That illustration may be replaced by a photograph; the decision is open, so the dark field is a resource of the sign-in screen, not of the rest of the product. This world explicitly rejects the default project manager (dark sidebar, purple accent, Inter everywhere) and the cream-and-terracotta style of AI tools.

**Key Characteristics:**

- Matte casing grey, white surfaces, near-black ink.
- One orange with a single job: the primary action and the brand's power dot.
- Function labels in small, letter-spaced capitals, like the screen printing on an appliance.
- Colored dots as status and role indicators, always accompanied by text.
- A single type family (Schibsted Grotesk) for everything.
- Fine rules and short, soft shadows; nothing floats.

## Colors

An appliance palette: warm neutrals with almost no chroma, a power-on orange and a “running” green.

### Primary

- **Power-on orange** (orange): the primary action button on each screen (“Sign in”, “Create project”), the inner dot of the brand mark, the sun in the sign-in illustration and the “project admin” role dot. White text on it reaches 4.83:1.
- **Toasted orange** (orange-ink): the one-pixel bottom edge under the primary button, which gives it the thickness of a physical key.

### Secondary

- **Running green** (green): live or correct state (server connected, session that lasts 30 days) and the “member” role dot. Never used for an action.
- **Signal red** (signal): errors, and nothing else: the dot of an error notice, the error text under a field and the border of an invalid field. It reaches 7.3:1 on white and 6.8:1 on the panel. It is darker and cooler than the orange so it is not confused with the primary action.

### Neutral

- **Ink** (ink): main text, titles, focused field border, keyboard focus outline, brand mark background.
- **Mid ink** (ink-2): secondary text, subtitles, tabs and filters at rest, secondary data cells.
- **Label ink** (ink-3): function labels, placeholders, counters, server footer. It meets 4.88:1 on the body and 5.54:1 on the panel.
- **Dot grey** (grey-dot): the hollow ring of the “read only” role. As a non-text graphic it reaches 3.5:1 on white (#8a8a84), above the 3:1 required for a graphic that is not text.
- **Rule** (rule): field borders, separator rules, the outline of the table and of active tabs and filters, the dashed border of notices.
- **Soft rule** (rule-soft): separators between table rows.
- **Body** (body): background of the work screens; the casing.
- **Panel** (panel): top bar, table header, the form half of the sign-in screen.
- **White** (white): work surfaces (table, fields, active tab and filter).
- **Dark field** (dark, dark-2, dark-ink, dark-dim): only in the visual half of the sign-in screen: near-black background, dimmed grille dots, light text and muted text.

### Named Rules

**The Power Button Rule.** The orange has a single job: the screen's primary action and the brand's power dot (including the sun in the illustration). As a role dot it marks the project admin, who is the person who can act on the project. A screen has at most one orange primary action. No links, backgrounds, headlines or decoration in orange.

**The Indicator Rule.** Status and role are stated with a 10px dot (8px in inline notes) plus a word: filled orange = project admin, filled green = member, hollow grey ring = read-only; green also = running. The dot never stands alone: the text carries the meaning and the color speeds it up. Wherever role dots appear, a legend explains them.

## Typography

**Display Font:** Schibsted Grotesk (with system-ui, sans-serif)
**Body Font:** Schibsted Grotesk (with system-ui, sans-serif)

**Character:** A single grotesque, firm and somewhat technical, in four weights (400, 500, 600, 700). Hierarchy comes from size, weight and spacing, not from switching families; the small capital labels act as screen printing.

### Hierarchy

- **Display** (600, 40px, 1.05, -0.03em): the title of each screen (“Sign in”, “Projects”) and the headline of the sign-in illustration. One per screen.
- **Body large** (400, 16px, 1.5): subtitle under the display, text typed into the sign-in fields, text of the large primary button.
- **Body** (400–600, 15px, 1.5): working text, table cells (name in 600), tabs and filters (500), buttons (600).
- **Section** (600, 22px, -0.02em): the title of a section within a work screen (“Sessions”, “Members”).
- **Body small** (400, 13–14px): help text, legends, server footer, notes.
- **Key** (700, 15px, 0.04em): project keys in tables (for example `CEI`).
- **Label** (600, 11px, 0.09em, UPPERCASE): function labels: field labels, column headers, the filter rail heading, the organization name above the user.
- **Brand** (700, 16–18px, -0.01em): the name “Ceiba Work” next to its dot.

### Named Rules

**The Screen Printing Rule.** The 11px letter-spaced capitals name a function (a field, a column, a group of controls); they do not announce a headline or sit above one as an eyebrow.

**The One Family Rule.** Schibsted Grotesk for everything. The weight of each font file counts against the interface's budget; a second family has to justify its weight.

## Layout

The work screens have a 64px top bar (panel, bottom rule) divided into brand (240px), tabs and user, with 32px side margins. Below it, a grid with a fixed 240px rail plus flexible content, with 48px between columns and 40px of breathing room on top. The rail holds the filters and their legend; the content opens with the display title and the actions aligned bottom right, and the table below.

The sign-in screen is a 50/50 split: on the left, the dark field with the illustration, the brand at the top at 40/48px and the headline at the bottom; on the right, the centered form with a maximum width of 420px, the sign-up link at the top right and the server and language footer at the bottom.

The spacing rhythm moves in 4px steps with a preference for 8, 12, 20, 24, 32, 40 and 48. Tables use fixed-width columns for short data and a flexible column for the name. The mockups are drawn at 1440×900 and adapt to narrow screens (D36).

**Mobile** (below 900px): the sign-in screen drops the dark half and carries the brand above the form; the top bar keeps only the brand dot, the tabs and the avatar, and the language selector moves into the person's menu; tables hide the secondary columns (email, dates) and the organization role moves under the name; the project members table stacks each row (name and action on top, the role selector below); the rail goes after the content; a section's primary button takes the full width. Nothing scrolls sideways.

## Elevation & Depth

A hybrid system of tones and short shadows. The main depth is tonal: grey body, lighter panel, white surface. Shadows are soft, short in travel and almost always combined with a one-pixel rule outline; no element floats at rest apart from the table.

### Shadow Vocabulary

- **Piece outline** (`box-shadow: 0 0 0 1px #d4d4ce`): active filter and some of the other white pieces; a border drawn as a shadow.
- **Selected piece** (`box-shadow: 0 1px 2px rgba(0,0,0,.08), 0 0 0 1px #d4d4ce`): active tab in the top bar.
- **Tray** (`box-shadow: 0 0 0 1px #d4d4ce, 0 8px 24px -16px rgba(0,0,0,.25)`): the table, the main work surface.
- **Power key** (`box-shadow: 0 1px 0 #9a3a13, 0 4px 10px -4px rgba(194,76,28,.6)`): the primary button; a one-pixel toasted edge and a short orange halo beneath it.
- **Focus halo** (`box-shadow: 0 0 0 3px rgba(194,76,28,.18)`): focused text field, together with the ink border.
- **Modal** (`box-shadow: 0 0 0 1px #d4d4ce, 0 28px 56px -28px rgba(27,27,26,.45), 0 2px 6px rgba(27,27,26,.06)`): the only piece that truly floats, over a 42% ink scrim.

### Named Rules

**The Tray Rule.** The work surface (the table) is the only piece at rest with a distance shadow; everything else is distinguished by tone and outline. An open modal sits above everything with its own shadow.

## Shapes

Softly rounded corners in four steps according to the size of the piece: 6px for small pieces (tabs, filters, the eye button), 8px for fields and buttons, 10px for the large sign-in button and notices, 12px for the table. Indicators, the brand mark and the avatar are perfect circles. Borders are one-pixel rules; the dashed border is reserved for notices and empty states. Icons are inline SVG strokes 1.6–2px thick, 14–18px, in the text color.

## Components

### Buttons

A physical key: solid, with a marked edge, no gloss.

- **Shape:** soft corners (8px; 10px on the full-width sign-in button).
- **Primary:** orange background, white 600 text, 12px 20px padding, optional white stroke icon on the left (action) or on the right (forward). On the sign-in screen it takes the full width at 52px tall.
- **Secondary:** white background, ink 600 text, rule outline with a one-pixel bottom edge; panel on hover. For “Cancel” and supporting actions (“Join with a code”).
- **Hover / Focus:** the primary darkens to `#b14417`; keyboard focus with a 2px ink outline offset by 3px.
- **Submitting:** the primary button lightens (`#cf7651`), becomes `aria-disabled`, changes its text to the action in progress (“Joining…”, “Creating…”) with a 14px stroke spinner, and the fields become read-only. The spinner stops under `prefers-reduced-motion`.
- **Action link:** ink 600 text without underline (“Open”, “Go back to it”), aligned to the right of the row.

### Chips / Filters

- **Style:** filter rows spanning the rail's width, ink-2 500 text with an ink-3 counter on the right, 8px 10px padding, 6px corners.
- **State:** the active one turns into a white surface, ink text and rule outline.

### Cards / Containers

- **Corner Style:** 12px for the table.
- **Background:** white on the grey body.
- **Shadow Strategy:** tray shadow (see Elevation & Depth).
- **Border:** rule outline drawn as a shadow; rows separated by soft rule.
- **Internal Padding:** 24px on the sides; 64px rows, 44px header on panel with function labels.
- **Selected row:** very light tinted background.
- **Notice:** box with a dashed rule border, 10px corners, 16px 24px padding, ink-2 text with the data in ink.

### Inputs / Fields

- **Style:** white surface, 1px rule border, 8px corners, 50px tall (44px for search), stroke icon on the left in ink-3, 16px text (15px for search). Label with a function label 8px above.
- **Focus:** the border turns ink with a 3px focus halo.
- **Password:** 32px eye button, 6px corners, focus with an ink outline.
- **Error:** signal red border and, below, the message in 13px signal red 500 with an 8px dot. The message names the problem and how to fix it. It is shown on submit, not while typing.
- **Help:** 13px ink-2 text under the field, where the error goes when there is one.
- **Read-only:** panel background and ink-2 text.
- **Code:** 18px 600, uppercase with 0.14em spacing, for team codes and project codes. The project key uses a 200px field in 700 and uppercase.
- **Counter:** ink-3 tabular figures to the right of the label (“12 / 80”); turns signal red when the limit is exceeded.

### Dialogs

A modal only for a short task that interrupts on purpose: joining a project, creating a project.

- **Shape:** white surface with 12px corners and modal shadow, over a 42% ink scrim. Fixed width depending on the task (480px for one field, 560px for a form).
- **Header:** 24px 600 title (-0.02em) with an ink-2 help sentence below, and on the right a 32px ✕ button (1.8px stroke).
- **Body:** 24px 32px padding, 22px between fields.
- **Footer:** panel strip with a top rule; “Cancel” (secondary) and the orange primary action, aligned right.
- **Notice:** panel box with a rule outline and 10px corners: a 10px dot and a sentence in ink 600 followed by the explanation in ink-2. Signal red if it is an error, green if it is not (“You're already a member of this project.”).
- **Motion:** enters rising 8px over 220ms with an exponential ease-out curve; no motion under `prefers-reduced-motion`.
- **Keyboard:** opens with `showModal()`, focus goes to the first field, Escape closes it and focus returns to the button that opened it.
- **Single choice:** a radio group is shown as a white piece with an ink outline and a drawn radio dot (Scrum template).

### Navigation

- **Top bar:** 64px panel with a bottom rule; brand on the left, tabs in the center, organization (label) and user (600) with a 34px circular avatar on the right.
- **Tabs:** ink-2 500 text, 8px 14px, 6px corners; the active one is a white piece with the selected-piece shadow and ink text.

### Menus

- **Person menu:** the avatar in the bar is a button (with the person's organization, name and an arrow) that opens a menu: a header with name and email, “My account”, the organizations when there are two or more (name, role as a label and a check mark on the open one; long names are cut and a long list scrolls), “Join another organization”, “Create an organization” (where the server allows it), the language (mobile only) and “Sign out”. White surface, 10px corners, rule outline and short shadow; 40px rows with an ink-2 stroke icon; panel on hover.
- **Row menu:** the same menu, opened from a row's “more” button (32px, three drawn dots), with the actions for that person. It closes with Escape or on a click outside.
- **Row text action:** ink 600 text, without underline, with an orange underline on hover (“Close”, “Remove”, “Leave”, “Readmit”).

### Shareable codes

- **Code box** (team code, project code): white piece with a rule outline in the rail; the code in 18px 700 without breaking, a 13px help sentence and the small secondary buttons “Copy” and “Regenerate”; “Copied” with a green dot after copying.
- **Code shown once** (one-time code): inside its modal, a panel box with the code in 18px 600 in groups of 8 and its expiry below.

### Work sections and forms

- **Section:** Section title with an ink-2 sentence below and its action on the right; 40px between sections.
- **Section form** (change the password): white piece with a rule outline, 28px 32px padding and at most 560px wide; the fields are those of the modals.
- **Role selector:** native 40px `select` with the chosen role's dot on the left; it saves on selection and reverts to the previous value if rejected.
- **Options with a dot:** in a modal, each role is a white piece with a drawn radio, dot and word, and its description below; the chosen one has an ink outline.
- **Stacked table:** on mobile, each row of the project members table stacks into two lines.

### Role and status indicators (signature)

A 10px dot next to the role's word, 8px apart: filled orange (project admin), filled green (member), 2px hollow grey ring (read-only). Status notes use an 8px green dot. The filter rail ends with a legend that explains each dot by what the person can do.

### Brand

An ink circle (26px; 30px in light on the dark field) with a centered orange dot, like an appliance's power-on pilot light, followed by “Ceiba Work” in 700.

### Sign-in illustration

A speaker-grille dot field on a regular grid (13px pitch, 1.3px radius), generated in code as SVG: dimmed dots for the background, light and mid dots to draw the ceiba tree (a short, massive trunk with buttress roots, thick open branches and a rounded crown in layers that runs off both sides, like the old ceibas of town squares) and a single orange dot as the sun. It is provisional: it may be replaced by a photograph.

- **Motion:** the dots of the tree grow under the pointer (up to a 6.4px radius, without touching each other) and the ones on its path turn white and stay for 450ms, leaving a short trail that shrinks back over 900ms. Only the tree reacts: not the ground, the background or the sun, and the trail is never orange (The Power Button Rule). No motion under `prefers-reduced-motion`.

## Do's and Don'ts

### Do:

- **Do** reserve the orange (#c24c1c) for the screen's single primary action, the brand dot and the project admin dot.
- **Do** pair every colored dot with its word, and put a legend wherever role dots appear.
- **Do** name fields, columns and groups with 11px, 600, 0.09em uppercase function labels.
- **Do** separate layers by tone (body #e9e9e5, panel #f7f7f4, white) and 1px rules rather than by shadows.
- **Do** use tabular figures only where there are aligned figures: counters, table dates, filter counts. In running text they widen periods and commas (“lucia . m”).
- **Do** draw icons as inline SVG strokes in the text color.

### Don't:

- **Don't** use a dark sidebar, a purple accent or Inter as the only font: that is the default project manager this world rejects.
- **Don't** fall into the cream-and-terracotta house style of AI tools.
- **Don't** use the orange for links, section backgrounds, headlines or error states; errors go in signal red.
- **Don't** use signal red for anything that is not an error.
- **Don't** put an uppercase eyebrow above a headline; labels name functions.
- **Don't** take the dark field out of the sign-in screen.
- **Don't** show a status dot without its text.
