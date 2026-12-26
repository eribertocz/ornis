# Experience standard

## Purpose

Every screen, assistant and message of `ornis` meets one standard. This file states it as
measurable rules, so that "easy" is checked by a test and not by opinion. It applies to every
other behavior file.

## Depends on

[`../02-principles.md`](../02-principles.md), [`../engineering/standards.md`](../engineering/standards.md)
(ENG-1.9, ENG-1.11 to ENG-1.15), [`../engineering/testing.md`](../engineering/testing.md) (TST-4).

## EXP-1 Easy

- **EXP-1.1.** Every task of an administrator MUST be reachable in at most 3 clicks from the
  first screen of the console.
- **EXP-1.2.** A task MUST NOT need a terminal, except: starting the trial door (INS-2), the
  server door (INS-4), and the rescue (ADM-5.3), whose audience has one.
- **EXP-1.3.** Every assistant MUST check its preconditions by itself before it changes
  anything, and MUST state each unmet one with the exact step that fixes it.
- **EXP-1.4.** Every question of an assistant MUST have a recommended answer already selected, except a free text,
  a "Back" action except in the first, and a visible count of steps done and remaining.
- **EXP-1.5.** Before each release, persons who are not technical MUST complete, without help
  and in under 5 minutes each: make a backup, apply an upgrade, and add a device. A release that
  fails this test MUST NOT be published (TST-4).

## EXP-2 Fast

- **EXP-2.1.** A first installation on one computer MUST take 15 minutes or less from the first
  screen to the first sign-in, measured as PRF states.
- **EXP-2.2.** Every screen MUST answer an action in under 1 second, or show progress within 1
  second.
- **EXP-2.3.** A task that pauses the platform MUST state the length of the pause before the
  administrator confirms it, and MUST be scheduled at an hour the administrator accepts.

## EXP-3 Secure and reliable

- **EXP-3.1.** An installation MUST be secure from its first start, with no later hardening step.
- **EXP-3.2.** An action that removes data, removes access or pauses the platform MUST ask for
  confirmation and MUST state its effect in one sentence.
- **EXP-3.3.** Every assistant that changes the installation MUST return it by itself to its
  previous state when a step fails, and MUST then state what happened and what to do.
- **EXP-3.4.** Every assistant MUST verify its result before it reports success.

## EXP-4 Clear

- **EXP-4.1.** Every error a person reads MUST state what happened and what to do next, in the
  person's language, without a code as its only content. The code is shown beside the text.
- **EXP-4.2.** Every text a person reads MUST be professional and exact: the correct term, plus
  a short help text in plain words. Figures of speech and analogies MUST NOT appear in the
  product.
- **EXP-4.3.** Texts exist in Spanish and English from the first version. Spanish uses the
  formal address ("usted"). The list of regional formats is the one Ceyx publishes. Adding a
  language MUST NOT require a code change (ENG-1.9).
- **EXP-4.4.** `ornis` MUST pass the chosen language to each module through that module's
  published configuration, where the module accepts one.

## EXP-5 Modern and accessible

- **EXP-5.1.** Every screen MUST work on a phone, a tablet and a desktop computer, in light,
  dark, high-contrast and forced-colors themes. On a phone, no title is larger than the title token:
  the size of a figure is only for wider screens.
- **EXP-5.2.** Every screen MUST meet WCAG 2.2 level AA, including full keyboard use and screen
  reader use (ENG-1.13).
- **EXP-5.3.** Sign-in uses passkeys wherever the identity provider offers them (IDP-2).

## EXP-6 Private

- **EXP-6.1.** `ornis` MUST NOT open a connection outside CFG-3
  ([`../reference/configuration.md`](../reference/configuration.md)) (ENG-1.14).
- **EXP-6.2.** The check for a new version sends nothing but the request for the public
  compatibility table.

## EXP-7 Look and sketches

- **EXP-7.1.** The console MUST use only the interface design tokens Ceyx publishes
  (`ceyx.design_tokens`), never the chart palette, and MUST NOT contain a literal color, size,
  typeface or duration (ENG-1.12). In its own screens the colors are those of EXP-7.8.
- **EXP-7.2.** Inside Ceyx, the console piece receives the tokens live from the host. In its own
  screens, each `ornis` version carries the tokens of the Ceyx version of its row of the
  compatibility table. A missing token is requested from Ceyx, never invented.
- **EXP-7.3.** Before a screen is implemented, the specification author MUST present its sketch
  (light and dark, phone and desktop) at a link that opens on a phone. The maintainer approves
  it, and it is committed in `spec/behavior/sketches/catalog/` as EXP-7.5 states. When the screen works, it is shown beside its sketch to
  the maintainer; the image approved then is committed as the reference of the image test (TST-4.2).
- **EXP-7.4.** Changing an approved screen requires showing the old and the new side by side to
  the maintainer.
- **EXP-7.5.** **A sketch is the minimum.** The sketches approved for 0.3.0 are `spec/behavior/sketches/catalog/0.3.0.html`, one page that opens in a browser with
  no network (decision 66). A real screen asks the person for no more questions, actions or typing than its sketch, and shows
  every state and way out that the sketch has. It may be better: a difference that a person sees follows EXP-7.4. Its sentences in both languages
  are those of the sketch, except where a rule or [`../reference/texts.md`](../reference/texts.md) gives the text. Where a sketch and a rule differ, the rule
  wins, and the difference is a `spec-defect`. What the page marks as only in the sketch, its data, and the screen named as set aside are not part of the product.
- **EXP-7.6.** **Movement.** The console moves as its sketches do, and never less. Movement says where a thing comes from, where it goes or that a press was received; nothing
  moves only as an ornament. Each change of page, dialog, step of a task, row that arrives or leaves, and press has one.
  1. It uses only the durations and easings of the design tokens, and changes only `transform` and `opacity`, so that it does not lay out the page again.
  2. It never delays the person: a press is answered in the next frame, a press during a movement acts at once, and the movement goes on from where it was, without a jump.
  3. What arrives late moves nothing that the person already sees.
  4. With reduced motion asked in the system, things change in their place without moving, and no information is lost.
  5. On the reference machine, with the processor slowed 4 times to stand for a modest phone, no movement has a frame longer than 50 ms, and the page moves nothing by itself
     (a layout shift of 0.02 at most).
- **EXP-7.7.** **The logo.** It is one bird, whose body, wing and feather are each inside the other: the platform holds the modules, and each module its parts. Its files are those of
  `spec/behavior/brand/`; the product embeds them as they are, never drawn again, stretched, turned, recolored, nor given a gradient, an outline or a shadow. The bird looks to the right.
  A change of them follows EXP-7.4.
  1. **Which one.** `ornis-logo-line` has the bird and the name in one line, and `ornis-logo` the bird over the name, already as outlines, so that no typeface is needed; `ornis-mark` is the bird alone,
     from 40 px; `ornis-mark-small` is another drawing with less detail, below 40 px. Each has its `-dark` for a dark ground, and it changes with the theme without a reload.
  2. **One ink.** `ornis-mark-ink`, and `ornis-mark-ink-small` below 40 px, are for paper and for the two themes of high contrast. They take the color of the text, so they are placed in the page and not as an image.
  3. **Icons.** `ornis-favicon` is that of the tab of the browser; `ornis-icon` that of the application and of the shortcut; `ornis-icon-square` where the system cuts the corners. The images
     `ornis-icon-192`, `ornis-icon-512`, `ornis-icon-maskable-512` and `ornis-apple-touch-icon` are used as they are. The build makes any other size from `ornis-icon`, or from `ornis-mark-small` below 40 px, in real pixels.
  4. **Room.** Around it stays free at least a quarter of the height of the bird. On a ground of another color or on a picture goes `ornis-icon` or one ink.
  5. **Movement.** On the first page that a person sees and on the end of the installation, `ornis-mark-moving` plays once, with the durations that the file has. It never stands for a wait. With reduced motion asked in the
     system, `ornis-mark` takes its place. Nowhere else does the logo move.
  6. **For whoever does not see it,** it says "Ornis" once; beside the written name it says nothing.
- **EXP-7.8.** **The colors.** In its own screens, the console has the night palette of Ornis: `spec/behavior/brand/ornis-colors.json` gives, for each theme, the value of each color role of
  `ceyx.design_tokens` that the console uses, and takes the place of the value of Ceyx. Everything else of that document stays: sizes, typefaces, durations. Inside Ceyx the piece has the colors of its host (EXP-7.2).
  1. The night blue is for the brand, the actions, the links and the focus; it never says a state. A link in a text is underlined. The orange of the beak is not a color of the interface.
  2. A role that the console uses and the file does not give fails the build. It is asked of the maintainer, never invented.
  3. Each pair of text and ground that a screen draws has the contrast of WCAG 2.2 AA, and 7:1 in the two themes of high contrast.

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Walk every administrator task from the first screen | 3 clicks or fewer | EXP-1.1 |
| 2 | An assistant started with an unmet precondition | Nothing changed; the step that fixes it is shown | EXP-1.3 |
| 3 | A step of an assistant fails midway | Previous state restored; cause and next step shown | EXP-3.3 |
| 4 | Every error key of the catalog | Has "what happened" and "what to do" in es and en | EXP-4.1, EXP-4.3 |
| 5 | Every screen under the accessibility check, four themes, three sizes | No violation | EXP-5.1, EXP-5.2 |
| 6 | Network capture of a full installation with every offer declined | Only connections of kind `always` | EXP-6.1 |
| 7 | Scan of the console sources for literals | None | EXP-7.1 |
| 7a | The console at its own address and inside a host with other colors; a role taken out of the file of colors | The night palette; the colors of the host; the build fails and names the role | EXP-7.8 |
| 8 | Image test of each approved screen | Equal to the reference of its engine (TST-4.2) | EXP-7.3 |
| 9 | Each task that a sketch shows, walked in the sketch and in the real console | The real one has no more questions, actions or typed fields | EXP-7.5 |
| 10 | Every movement of the console, with the processor slowed 4 times; a second press in the middle of each; reduced motion | No frame over 50 ms, only `transform` and `opacity`; the second press acts at once; nothing moves and nothing is missing | EXP-7.6 |
| 11 | The logo at 16, 32, 40 and 96 px, in the four themes, at 1 and 2 pixels for each point; the same page read by a screen reader; the first page with and without reduced motion | The drawing of its size and ground, in one ink with high contrast; "Ornis" said once; it moves once, or not at all | EXP-7.7 |
