# Caliper design

All colours, distances, sizes of text and movements are in `ui/src/styles/tokens.css`.

## Look

- The colours of both looks follow Super Productivity's default theme. Small red, orange and green
  texts are a little darker or lighter, to be readable.
- Surfaces are flat: no gradients, no blur, no glow. Only the logo has gradients.
- Colour is for what matters now: the running timer, what is overdue, the main button.
- Two edges run through every list. Icons start at the first, text at the second. The background of a
  row reaches 8 px further out.
- Screens with one column have a fixed greatest width. The planner, calendar, boards and focus take
  all there is.

## Languages

- Layouts use logical directions, so Persian is a true mirror image, and each task takes its
  direction from its own text.
- Persian is set in Vazirmatn, with its own sizes and higher lines. English uses Segoe UI Variable
  from Windows.
- Numbers, dates and durations go through `ui/src/lib/i18n.svelte.ts`.

## Movement

Whatever can be pressed, moved or changed answers with movement, and only then: nothing moves by
itself.

- Only `transform`, `opacity` and `clip-path` are animated.
- A click takes effect at once. A new movement starts from where things are, so it can be interrupted.
- `scripts/springs.mjs` turns springs into `linear()` curves. Their names say what they are for:
  press, slide, open, settle.
- "Less motion", in Windows or in the settings, sets all times to 0.

| In `ui/src` | Does |
|---|---|
| `.press` in `styles/base.css` | Hover and press of buttons, rows and entries |
| `Segments.svelte`, `Switch.svelte`, `PlayPause.svelte` | The one choice between few, the one switch, the one play button |
| `lib/flow.svelte.ts` | Lists: what stays glides to its new place, the new comes in, the old fades |
| `lib/drag.ts` | Cards that are lifted, follow the pointer and show where they would go |
| `lib/turnPage.ts` | From one screen, week, month, board or tab to another |
| `lib/turnOver.ts` | Another language or look |
| `lib/widen.ts` | The page makes room for the sidebar and the details |

Places with the class `stage` cut off what moves in them. `@property` names such as `--left` are
registered as lengths: do not use them for percentages.

## On a phone

The Android app shows the same screens. What differs is in `ui/src/styles/phone.css` and behind
`onPhone` or `[data-phone]`, so Windows never sees it.

- Whatever comes over the page comes up from the lower edge and can be pulled down again:
  `Sheet.svelte`, and every dialog and menu.
- `Dock.svelte` is the way around. The sidebar is the sheet behind its last button.
- A finger that rests lifts a thing, and shows its menu when it is let go in the same place. Pushed
  to the side, a task is done or gets another day. See `lib/touch.ts`.
- Android's way back goes through what is open, one by one: `lib/layers.svelte.ts`.
- What is pressed is at least 44 px high. Nothing depends on hovering: the build turns `:hover` into
  `:active`.
- The columns of the planner and of boards fill the page one by one, and the next one peeks in.
- What a mouse shows by hovering, a finger shows by touching: the number of a column or a day in the
  charts stays until the next touch. A finger that rests on a day of a habit takes one away.
- `node scripts/phone-check.mjs` and `phone-check-screens.mjs` check all this without a phone. The
  second one goes through every screen and what the guide promises. `phone-check-access.mjs` looks for
  what is too small to hit or too pale to read, for buttons without a name and for large text cut off.

## Words

Short, plain and friendly. A message says what happened and offers the way back. Persian is written
as people speak it.

## The logo

See the [logo kit](../brand/README.md).
