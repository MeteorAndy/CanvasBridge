# CanvasBridge Design System

This project follows the Figma design language, adapted from a marketing system
to a compact native image-production workspace.

Source: [VoltAgent/awesome-design-md - Figma DESIGN.md](https://github.com/VoltAgent/awesome-design-md/blob/664b3e78fd1a298ba11973822da988483256d4b4/design-md/figma/DESIGN.md)
(MIT License, source commit `664b3e78fd1a298ba11973822da988483256d4b4`).

## Product Character

- Precise, image-first, monochrome, and quietly expressive.
- Application chrome uses black, white, and soft neutral surfaces. Generated
  images provide the dominant color.
- Hierarchy comes from contrast, spacing, and 1px hairlines rather than nested
  cards, gradients, or decorative effects.
- Use an 8px spacing rhythm, with 4px only for compact internal gaps.
- Keep interface labels, buttons, tabs, tags, statuses, paths, model names, and
  technical metadata on one line. Truncate or scroll horizontally when needed.
- Prompts, errors, notes, and other user-authored prose may wrap.

## Color Roles

Light theme:

- Canvas: `#f7f7f5`
- Surface and sidebar: `#ffffff`
- Hover and selected-soft surface: `#f1f1f1`
- Hairline: `#e6e6e6`
- Primary ink and action: `#000000`
- Secondary ink: `#353535`
- Muted ink: `#737373`

Dark theme:

- Canvas: `#111111`
- Sidebar: `#161616`
- Surface: `#1f1f1f`
- Raised surface: `#282828`
- Hover and selected-soft surface: `#303030`
- Hairline: `#424242`
- Primary ink and action: `#ffffff`
- Secondary ink: `#d6d6d6`
- Muted ink: `#9a9a9a`

There is no user-selectable accent. Primary and selected states are black on
light surfaces and white on dark surfaces. Success, warning, and error retain
semantic green, amber, and red so meaning is not reduced to monochrome.

## Typography

Use the system UI stack with Chinese-capable fallbacks. Maple Mono is reserved
for paths, dimensions, timestamps, counters, and technical metadata.

| Role | Size | Weight | Line height |
| --- | ---: | ---: | ---: |
| Window title | 18px | 700 | 1.25 |
| Section title | 16px | 700 | 1.3 |
| Control and body | 13px | 400-650 | 1.45 |
| Field label | 12px | 600-650 | 1.35 |
| Metadata and tag | 11px | 400-650 | 1.35 |

Letter spacing is always `0`. Text size never scales with viewport width.

## Geometry And Sizing

- Standard control: `40px` high with `13px` text.
- Primary action: `44px` high with `13px` text.
- Compact utility control: `34px` high with `12px` text.
- Icon button: `40px` square.
- Checkbox and radio: `18px` square in a `40px` label row.
- Tags and statuses: at least `22px` high with `11px` text.
- Inputs and compact controls use `6px` radius; image cards and dialogs use
  `8px` radius.
- Touch environments raise interactive targets to at least `44px`.

Do not introduce a one-off height, radius, or type size when an existing tier
fits the component.

## Component Rules

- Primary buttons use the primary ink as their fill and inverse text.
- Secondary buttons use a neutral surface and 1px hairline.
- Icon-only buttons include an accessible name and tooltip.
- Inputs and selects share a `40px` height, border, radius, type size, padding,
  and focus treatment.
- Navigation tabs use a flat underline. Mode and filter selectors use equal-size
  segmented controls with a solid selected state.
- Page regions remain unframed. Cards are reserved for repeated image results,
  gallery items, dialogs, and genuinely framed tools.
- Cards use a 1px border and no resting shadow. Shadow is limited to hover,
  dialogs, and floating toolbars.
- Toolbars stay on one row and use horizontal overflow only as a last resort.

## Layout

- Desktop uses a fixed creation sidebar and flexible preview or gallery area.
- Settings use three horizontal columns at the native minimum window size.
- Every grid track that can contain dynamic content uses `minmax(0, 1fr)`.
- The native window minimum is `820x620`; all primary workflows remain usable at
  that size without horizontal page scrolling.

## Motion And Accessibility

- Motion is limited to `160ms` state transitions and one-pixel press or hover
  movement.
- Respect `prefers-reduced-motion`.
- Maintain visible focus, accessible names, keyboard navigation, and semantic
  roles.
- Never encode status using color alone.

## Avoid

- Marketing-scale typography, oversized color blocks, gradients, decorative
  blobs, and ornamental cards.
- Wrapped short labels, buttons, tabs, chips, statuses, paths, or model names.
- Multiple simultaneous accent colors in application chrome.
- Cards nested inside other cards.
