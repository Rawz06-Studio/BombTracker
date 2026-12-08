# Writing a pack

A **pack** is a folder of YAML files and images. It describes a game (its
items, hint zones, lists of values) and **layouts** that place those items on
screen. BombTracker draws whatever the packs describe: nothing about a game is
written in the app itself.

This guide walks through a small pack, then lists every key. The official pack,
[`oot`](https://github.com/Rawz06-Studio/BombTracker-packs/tree/main/packs/oot), is the reference example: open its
files next to this guide. Official and community packs live in the
[pack store](https://github.com/Rawz06-Studio/BombTracker-packs), not in the
app: §13 explains how to publish yours there.

You need no programming knowledge, only a text editor. The
[complete specification](docs/05-format-packs.md) is in French.

## Contents

1. [Try it in five minutes](#1-try-it-in-five-minutes)
2. [How a pack is read](#2-how-a-pack-is-read)
3. [The manifest: `pack.yaml`](#3-the-manifest-packyaml)
4. [A game: items and lists](#4-a-game-items-and-lists)
5. [Images](#5-images)
6. [Layouts](#6-layouts)
7. [Backgrounds and slots](#7-backgrounds-and-slots)
8. [Hints and notes](#8-hints-and-notes)
9. [Themes and styles](#9-themes-and-styles)
10. [Presets](#10-presets)
11. [Checking a pack](#11-checking-a-pack)
12. [Common mistakes](#12-common-mistakes)
13. [Publishing to the store](#13-publishing-to-the-store)

## 1. Try it in five minutes

1. In the desktop app, open **Settings → Packs → Open packs folder**. It opens
   `Documents/BombTracker/packs`.
2. Create a folder `my-pack` there, with these files:

   ```
   my-pack/
   ├── pack.yaml
   ├── games/
   │   └── oot/
   │       ├── game.yaml
   │       ├── items.yaml
   │       └── images/        one image per item: fire-arrow.png, hookshot.png…
   ├── layouts/
   │   └── items.yaml
   └── themes/
       └── dark.yaml
   ```

3. `pack.yaml`:

   ```yaml
   id: my-pack
   name: My Pack
   version: 1.0.0
   tracker: "0.2"
   authors: [Your Name]
   description: A small tracker for Ocarina of Time.

   games: [oot]
   layouts: [items]
   ```

4. `games/oot/game.yaml` and `games/oot/items.yaml`:

   ```yaml
   name: Ocarina of Time
   files: [items]
   ```

   ```yaml
   items:
     fire-arrow: Fire Arrow
     hookshot:
       name: Hookshot
       steps:
         - { name: Hookshot }
         - { name: Longshot, image: longshot }
     gold-skulltula:
       name: Gold Skulltula Token
       counter: { max: 100 }
   ```

5. `layouts/items.yaml` and `themes/dark.yaml`:

   ```yaml
   name: Items
   game: oot
   theme: dark

   content:
     - row: [fire-arrow, hookshot, gold-skulltula]
   ```

   ```yaml
   background: "#1C2E31"
   font: { size: 11, color: "#FFFFFF" }
   item:
     size: 32
     missing: { opacity: 0.5, grayscale: true }
   ```

6. Put `fire-arrow.png`, `hookshot.png`, `longshot.png` and
   `gold-skulltula.png` in `games/oot/images/`.
7. Back in the app, click **⟳ Reload packs**. "My Pack" appears in the
   **Packs** screen, and the *Items* layout on the home screen (**Start with
   the default layouts**, or a new composition).

If something is wrong, the **Packs** screen shows the pack in red. Click the
status line: each error gives the file, the line, the column and, most of the
time, a suggestion. Fix the file, then **⟳ Reload packs** again.

> The browser version of BombTracker only shows the official packs. Write and
> test your packs with the desktop app.

## 2. How a pack is read

BombTracker does not scan the folders. It starts from `pack.yaml` and **follows
the names** written in it:

```
pack.yaml
├── games: [oot]              → games/oot/game.yaml
│                                 └── files: [items, keys]  → games/oot/items.yaml, keys.yaml
├── layouts: [items, notes]   → layouts/items.yaml
│                                 ├── theme: dark           → themes/dark.yaml
│                                 ├── background: frame     → backgrounds/frame.yaml
│                                 └── include: extras       → layouts/extras.yaml
└── presets: [side-by-side]   → presets/side-by-side.yaml
```

- A file nobody names is **not read**, and you get a warning
  ("… is not used"). That catches files you forgot to list.
- An image nobody uses gives a warning too.
- Every folder is optional.

### Writing names

| What | How | Examples |
| --- | --- | --- |
| **Keys** (words of the format) | `snake_case` | `hint_kinds`, `visible_if`, `max_color` |
| **Identifiers** (names you choose) | lowercase letters, digits, `-` | `hookshot`, `forest-medallion` |
| Displayed names | free text | `Forest Medallion` |
| Colors | hexadecimal, in quotes | `"#1C2E31"` |

A `_` means a word of the format; a `-` means a name you chose.

Items are always referred to **by name**, never by number or by their position
in an image. In a layout, `hookshot` is the item of the layout's `game:`;
`mm/hookshot` is the item of the game `mm`.

### YAML in a nutshell

- Indent with **spaces**, never tabs. Two spaces per level is the habit.
- `key: value` makes a map; `- value` starts a list entry.
- `[a, b, c]` is a short list and `{ key: value, key: value }` a short map.
- Put quotes around text that YAML could read as something else: `"20"`,
  `"?"`, `"#FFFFFF"`, `"0.2"`.
- Anchors (`&name`, `*name`) and tags (`!tag`) are refused: write things out.

Add this first line to any file to get completion and documentation in VS Code
(with the Red Hat YAML extension), adjusting the `../` to the file's depth:

```yaml
# yaml-language-server: $schema=../../../schemas/layout.schema.json
```

The schemas are `pack`, `game`, `game-file`, `layout`, `theme`, `background`
and `preset`, in [`schemas/`](schemas). Outside a clone of this repository,
point to the published copy instead:
`$schema=https://raw.githubusercontent.com/Rawz06-Studio/BombTracker/main/schemas/layout.schema.json`.

## 3. The manifest: `pack.yaml`

```yaml
id: my-pack                  # the pack's identifier, unique among all packs
name: My Pack                # shown in the app
version: 1.0.0               # your pack's version
tracker: "0.2"               # the BombTracker version the pack was written for, x.y
authors: [Your Name]
description: A small tracker for Ocarina of Time.

games: [oot]                 # folders under games/
layouts: [items, notes]      # files under layouts/, offered to the player
presets: [side-by-side]      # files under presets/
illustration: artwork        # an image of images/, behind the presets on the home screen
requires:                    # packs this one needs, such as the pack of its game
  oot: ">= 0.2"
```

| Key | Required | When absent |
| --- | --- | --- |
| `id`, `name`, `version`, `tracker` | yes | |
| `authors`, `description` | no | empty |
| `games`, `layouts`, `presets` | no | none |
| `illustration` | no | no artwork |
| `requires` | no | no other pack needed |

A pack can bring only layouts and use the game of another pack: name that pack
in `requires` with its lowest version, and write its items as usual. The pack
loads only when the required pack is installed, in the same major version and
no older (`>= 0.2` takes 0.2.0 or 0.9.1, not 1.0.0). The official `oot-compact`
pack works this way with `oot`. Themes, fonts, backgrounds and fragments stay
in each pack: copy the ones you need.

Only the layouts listed here are offered to the player. Fragments (§6.4) and
themes are read because a layout names them.

The `illustration` is best at 16:9 (1280×720 for example), with the subject on
the right: the preset name is written at the bottom left.

## 4. A game: items and lists

Each folder under `games/` is a game; the folder name is its identifier.

### 4.1 `game.yaml`

```yaml
name: Ocarina of Time
files: [items, keys]         # the other files of the game, in this folder

lists:                       # values an item can be marked with (§4.3)
  dungeons:
    show: { at: down, shift: { down: 12 } }
    values:
      - { id: unknown, label: "????" }
      - { id: forest, label: FOREST }
      - { id: fire, label: FIRE }
  modes:
    show: { at: up-left }
    values:
      - { id: vanilla, label: "" }
      - { id: mq, label: MQ }
```

`game.yaml` also declares what hints need: `zones`, `goals`, `locations` and
`hint_kinds` (§8).

You can split the items into as many files as you like (`items.yaml`,
`keys.yaml`, `songs.yaml`…). Each file starts with `items:` and must be listed
in `files:`.

### 4.2 Items

Every item goes forward and back through its states: a left click advances,
a right click goes back. There are three kinds of items.

**Toggle**: obtained or not. Just give its name:

```yaml
items:
  fire-arrow: Fire Arrow

  kokiri-sword:            # obtained from the start
    name: Kokiri Sword
    default: true
```

**Steps**: an ordered list, each step with its own name, image or text:

```yaml
  hookshot:
    name: Hookshot
    steps:
      - { name: Hookshot }
      - { name: Longshot, image: longshot }

  bomb-bag:
    name: Bomb Bag
    steps:
      - { text: "20" }
      - { text: "30" }
      - { text: "40" }
```

**Counter**: a number between `min` and `max`:

```yaml
  gold-skulltula:
    name: Gold Skulltula Token
    counter: { max: 100 }            # min: 0 and step: 1 when absent
```

| Item key | When absent |
| --- | --- |
| `name` | required (the short form `id: Name` gives it) |
| `image` | the image with the item's name (§5) |
| `steps` / `counter` | neither: the item is a toggle. Never both |
| `default` | not obtained, step 0, or `min` |
| `counter.min`, `counter.step` | `0`, `1` |
| `counter.show_zero` | `false`: at its minimum the counter is greyed out and shows no number (Triforce pieces). `true`: it stays lit and shows `0` (Gold Skulltulas) |
| `text` | where the step or counter text goes (§4.4); `{ at: down-right }` |
| `marks` | none (§4.3) |

### 4.3 Marks

A **mark** is a value attached to an item, independent of its progression: the
dungeon a medallion comes from, whether a dungeon is Master Quest… The middle
click cycles through the values of the item's first mark.

```yaml
  forest-medallion:
    name: Forest Medallion
    marks:
      dungeon: dungeons              # the values of the list `dungeons`

  forest-small-key:
    name: Forest Temple Small Key
    marks:
      mode: modes
    counter:
      max: { vanilla: 5, mq: 6 }     # the maximum depends on the mark
```

A mark can also list its own values (`mode: [vanilla, mq]`), or set its own
placement: `seen: { list: checked, show: { at: up-left } }`.

A list value has a `label`, an `image` (drawn over the item, at its size), both
or neither. Without a label it shows its id, unless it has an image. An empty
label (`""`) shows nothing: handy for the "nothing to say" value.

An item shows all its marks at once, each at its own place.

### 4.4 Where texts and marks go

The placement of an item's text and marks is written **once, in the game**, and
every layout that shows the item uses it.

```yaml
show: { at: down, shift: { down: 12 }, font_size: 13 }
```

- `at`: the anchor in the item's box: `center`, `up`, `down`, `left`, `right`,
  `up-left`, `up-right`, `down-left`, `down-right`.
- `shift`: a move from the anchor, with `up`, `down`, `left`, `right`, in
  pixels (of the background image, or logical units without one).
- `font_size`: a size other than the theme's.

From the most general to the most precise:

1. by default, the text at `down-right` and marks at `down`;
2. a list's `show:` applies to every item that uses the list;
3. an item's `text:`, or a mark written `{ list, show }` / `{ values, show }`;
4. a slot of a background can shift them a little more (§7).

## 5. Images

An image is named **without its extension**. BombTracker looks for it:

1. in the **sprite sheets** of the game (`sheets.yaml`, below);
2. in the game's `images/` folder, then in the pack's `images/` folder, as
   `.png`, `.svg` or `.webp`.

An item uses the image with its own name: drop `images/hookshot.png` and the
item `hookshot` uses it, with nothing to write. A name found in two places is
an error, never a silent choice.

### Sprite sheets

A sheet is one image cut into cells of the same size, **named** row by row.
Add `sheets` to `files:` in `game.yaml`, then write `games/oot/sheets.yaml`:

```yaml
sheets:
  items:
    file: images/items.png
    cell: 32x32
    names:
      - [deku-stick, deku-nut, bombs, bow, fire-arrow, dins-fire]
      - [slingshot, ocarina, bombchu, hookshot, longshot, ice-arrow]
      - [boomerang, lens, beans, hammer, _, light-arrow]   # "_" for an empty cell
```

Images: PNG, WebP, SVG. Fonts: TTF, OTF, WOFF2. SVG stays sharp at every size;
for pixel art in PNG, use `rendering: pixelated` in the theme.

## 6. Layouts

A layout is a file of `layouts/` that places items. It describes **rows,
columns and grids**, never pixel positions (except over a background, §7).

### 6.1 A layout file

```yaml
name: Items
game: oot              # the game of the item names
theme: dark            # optional: themes/dark.yaml

content:
  - row: [deku-stick, deku-nut, bomb-bag, bow, fire-arrow, dins-fire]
  - grid:
      columns: 3
      gap: 4
      items: [gold-skulltula, forest-medallion, forest-small-key]
```

Sizes are in **logical units**: 1 unit is 1 pixel at zoom x1. A layout keeps
the size it is written with: the window takes the size of the tracker, and the
player makes it bigger with the zoom of the toolbar (x1, x1.5, x2).

### 6.2 Nodes

Each entry of `content` is a node. A plain name is an item.

| Node | Short form | Long form |
| --- | --- | --- |
| item | `- hookshot` | `item: hookshot`, with `style`, `on` |
| `row` | `row: [a, b, c]` | `row:` with `gap`, `align`, `content` |
| `column` | `column: [a, b, c]` | `column:` with `gap`, `align`, `content` |
| `grid` | | `columns` (a number), `gap`, `items` |
| `text` | `text: Songs` | with `style` |
| `image` | `image: separator` | with `size` |
| `spacer` | `spacer: 8` | |
| `note` | `note: notes` | with `lines` and `width` (§8) |
| `hints` | `hints: [woth]` | `kinds`, `list`, `max`, `locations` (§8) |
| `popup` | | `trigger` (the item that opens it), `content` |
| `link` | | `link: https://…` with `text` or `image` |
| `include` | `include: extras` | a fragment (§6.4) |

- `gap`: the space between children; the theme's `item.gap` when absent.
- `align`: where children sit across the container: `start`, `center` or
  `end`. By default a row centres them vertically and a column puts them on the
  left.

```yaml
content:
  - row:
      gap: 8
      content:
        - column:
            align: center
            content:
              - text: Forest
              - forest-small-key
              - forest-boss-key
        - item: bomb-bag
          on:                         # replaces the default clicks
            left_click: retreat
            right_click: advance
  - popup:
      trigger: bottle
      content:
        - row: [red-potion, green-potion, blue-potion, fairy]
  - link: https://ootrandomizer.com
    text: OoT Randomizer
```

**Clicks.** `on:` accepts `left_click`, `right_click`, `middle_click`,
`wheel_up` and `wheel_down`. Each takes one action: `advance`, `retreat`,
`cycle_mark`, `cycle_mark_back` (previous mark), `scroll_forward`,
`scroll_back`, `toggle_popup` or `nothing`. By default: left click advances,
right click goes back, middle click cycles the first mark, and the wheel
scrolls. Scrolling depends on the item: on a counter it counts up or down, on
an item with marks it changes the first mark, otherwise it does nothing. A
popup's trigger opens the popup with a left click.

### 6.3 Showing a node only sometimes

Every node accepts `visible_if`:

```yaml
- text: Longshot!
  visible_if: { item: hookshot, at_least: 2 }

visible_if: { item: hookshot }                          # obtained
visible_if: { item: forest-small-key, mark: { mode: mq } }
visible_if: { not: { item: bow } }
visible_if: { all: [ { item: bow }, { item: fire-arrow } ] }
visible_if: { any: [ { item: hookshot }, { item: mm/hookshot } ] }
```

### 6.4 Reusing blocks: fragments and styles

A **fragment** is a file of `layouts/` that starts with `fragment: true`. It is
never shown alone; `include:` inserts it:

```yaml
# layouts/extras.yaml
fragment: true
game: oot
content:
  - row: [forest-medallion, fire-medallion, water-medallion]
```

```yaml
# in a layout
content:
  - include: extras
```

A **style** is a named set of theme properties (§9), applied with `style:` on
an item or a text.

That is all on purpose: **no parameters, no variables, no loops**. A little
repetition is better: every block written out in full can be adjusted on its
own.

## 7. Backgrounds and slots

A layout can be drawn over an image, with every item in a **named slot**. The
background is described once, in `backgrounds/<id>.yaml`; the layout only uses
slot names.

```yaml
# backgrounds/frame.yaml
image: frame-background          # an image of the pack's images/ folder
size: 335x433                    # the image size: it is the size of the layout
slots:
  deku-stick: { x: 28, y: 28, size: 35 }              # a square: top left corner and size
  deku-nut:   { x: 69, y: 28, size: 35 }
  bottle-1:   { x: 28, y: 150, size: 35 }
  notes:      { x: 10, y: 380, width: 200, height: 40 }   # a rectangle
  wallet:     { x: 193, y: 236, size: 35, text: { shift: { up: 3 }, font_size: 16 } }
```

```yaml
# layouts/frame.yaml
name: Frame
game: oot
background: frame
place:
  - deku-stick                        # goes into the slot with the same name
  - deku-nut
  - wallet
  - { slot: bottle-1, item: bottle }  # an item in a slot with another name
  - slot: notes                       # any node fits in a slot
    content:
      - note: notes
```

- `x`, `y`, `size`, `width`, `height` are pixels of the image. One slot per
  line: irregular spacing is fine.
- In a slot, the item fills the slot; another node takes the slot's size.
- A slot can shift the item's text (`text: { shift, font_size }`) or a mark
  (`marks: { dungeon: { shift: { down: 1 } } }`). The shift adds to the item's
  own.
- A fragment can have `place:` instead of `content:`. `- include: equipment`
  in `place:` adds its entries, which go into the slots of the including
  layout's background. Backgrounds that name their slots the same way share
  their lists this way; only the positions differ.
- A layout has either `place:` or `content:` (drawn over the image from the top
  left corner), not both.
- An empty slot gives a warning.
- `crop: { top: 20 }` takes pixels off the edges of the image (`top`, `right`,
  `bottom`, `left`, 0 by default), to put another layout right against this
  one without the frame between them. Slots keep the coordinates of the whole
  image; a slot cut by the crop is an error. The layout is the size of what is
  left.

[`oot/backgrounds/oot64.yaml`](https://github.com/Rawz06-Studio/BombTracker-packs/blob/main/packs/oot/backgrounds/oot64.yaml)
is a complete example.

## 8. Hints and notes

### Declaring hints in `game.yaml`

```yaml
zones:                         # places, for Way of the Hero, Barren, Path…
  kokiri-forest: Kokiri Forest
  lost-woods: Lost Woods
goals:                         # what a Path hint leads to
  gohma: Queen Gohma
locations:                     # the places that can be hinted
  frogs-2: Frogs 2
  skull-mask: Deku Theater Skull Mask

hint_kinds:
  woth:      { name: Way of the Hero, fields: [zone] }
  barren:    { name: Barren,          fields: [zone] }
  path:      { name: Path,            fields: [zone, goal] }
  always:    { name: Always,          fields: [location, item] }
  sometimes: { name: Sometimes,       fields: [location, item] }
  dual:      { name: Dual,            fields: [location, item, location, item] }
  free:      { name: Note,            fields: [text] }
```

Fields are `zone`, `goal` and `location` (chosen from the lists above), `item`
(an item of the game) and `text` (free).

### Hint lists in a layout

The layout needs a `game:`.

```yaml
content:
  - hints: [woth]                         # 5 free lines of Way of the Hero
  - hints:
      kinds: [barren]
      max: 3                              # 3 lines
  - hints:
      list: always
      kinds: [always]
      locations: [frogs-2, skull-mask]    # one line per location: only the item is typed
  - hints:
      list: sometimes
      kinds: [sometimes, dual, free]      # the first kind is the default of a new line
      max: 6
      width: 360                          # in logical units, 300 by default
```

`list` names where the hints are kept: two hint lists with the same `list`
show the same hints. It is the first kind when absent.

A hint list is drawn as a table, like a spreadsheet: one line per hint, one
column per field of the first kind, and a note. The player clicks a cell and
types; cells of a list (zones, goals, locations, items) suggest entries but
also accept free text.
A list with several kinds gets a first *Type* column.

### Notes

`note: notes` is a free text area. Its identifier works like `list`: two notes
with the same identifier share their text. `lines` sets its height (3 by
default) and `width` its width (240 logical units by default).

## 9. Themes and styles

`themes/<id>.yaml` sets colors, fonts and the look of items:

```yaml
background: "#1C2E31"
font: { file: fonts/outfit-bold.ttf, size: 11, color: "#FFFFFF" }

item:
  size: 32                                  # item size, in logical units
  gap: 4                                    # default space between nodes
  missing: { opacity: 0.5, grayscale: true }  # an item not obtained
  max_color: "#00FF00"                      # a counter or steps at their maximum
  rendering: smooth                         # or pixelated, for pixel art
  text: { file: fonts/visitor1.ttf, size: 18 }   # font of counters and step texts
  mark: { file: fonts/visitor1.ttf, size: 14, color: "#FFFFFF" }  # font of mark labels

styles:
  big:     { size: 48 }
  title:   { font: { size: 14 }, color: "#FFD200" }
  go-mode: { glow: glow }                   # an image turning slowly behind the obtained item
```

- A layout without a theme uses the tracker's default theme.
- Fonts are files of the pack, by path. If a font cannot be read, the text uses
  the system font.

## 10. Presets

A preset is a ready-to-use arrangement of layouts, offered on the home screen.

```yaml
# presets/keysanity.yaml
name: Keysanity
arrangement:
  row:
    - items
    - column:                   # keys above notes, at the right of the items
        - keys
        - notes
```

- `row` and `column` nest freely. Each layout keeps its size: a row is as wide
  as its layouts side by side, a column as tall as its layouts one under the
  other. There is no percentage.
- A plain name is a layout of the same pack; `pack/layout` is a layout of
  another pack.
- Without `arrangement`, `layouts: [a, b]` puts layouts side by side.
- The app saves presets in this format too: choose layouts on the composition
  screen, then *Save as preset…*.

## 11. Checking a pack

BombTracker checks the whole pack **when it loads it**. Any error stops the
pack from loading and is shown with its place and a suggestion:

```
error: unknown item `oot/hookshoot`: did you mean `hookshot`?
  --> layouts/items.yaml:6:37
  |
6 |   - row: [fire-arrow, kokiri-sword, hookshoot, bomb-bag]
  |                                     ^
```

**Errors** (the pack does not load): badly formed YAML; an unknown key (with
the closest one suggested); a missing required key; a value of the wrong type;
an invalid or duplicated identifier; an unknown item, list, layout, style,
slot or image; `steps` and `counter` together; an `include` loop.

**Warnings** (the pack loads): a file nobody names, an image or font never
used, an empty slot.

If a pack that loaded before now has errors, the app keeps using its last valid
version until you fix it.

From a clone of the repository, the command line checks packs the same way, and
fails on any error:

```bash
cargo run -p tracker-cli -- validate path/to/my-pack
```

## 12. Common mistakes

| Symptom | Cause | Fix |
| --- | --- | --- |
| `… is not used` | The file is not named anywhere. | Add it to `files:`, `layouts:`, `presets:`, or `include:` it. |
| `unknown key` | A typo, or a key in the wrong place. | Read the suggestion; check the indentation. |
| An item has no image | No file with the item's name. | Name the file after the item, or set `image:`. |
| `"20"` shows as a number, or `?` breaks the file | YAML read the value as something else. | Put the text in quotes. |
| The file does not load at all | A tab in the indentation. | Indent with spaces only. |
| A label shows the value's id | The list value has no `label`. | Add `label:`, or `label: ""` to show nothing. |
| A hint list is refused | The layout has no `game:`. | Add `game: oot` at the top of the layout. |
| An image is ambiguous | The same image name in two places (a sheet and a folder, or two folders). | Rename one of them. |
| The pack does not appear | It is not in the packs folder, or not reloaded. | Check `Documents/BombTracker/packs/<pack>/pack.yaml`, then **⟳ Reload packs**. |

## 13. Publishing to the store

The app ships no pack. On first launch it installs `oot` from the
[pack store](https://rawz06-studio.github.io/BombTracker-packs/); every other
pack is one click away in **Packs › Store**. The store is built from the
[BombTracker-packs](https://github.com/Rawz06-Studio/BombTracker-packs)
repository.

To publish a pack, or a new version of one:

1. Fork BombTracker-packs and put your pack in `packs/<pack-id>/`.
2. Fill in `pack.yaml`: a new `version` for every change (players are offered
   the update only when it goes up), `requires` for the packs it builds on
   (`oot: ">=1.0"`), and `tracker` for the app version it was written for.
3. Add a `README.md` next to `pack.yaml`: what the pack is for, its authors,
   and where its images come from with their licence. Only publish images you
   may share.
4. Optionally, try your fork as a store: turn on GitHub Pages and Actions for it,
   let its workflow publish the store, then paste the address of your
   fork (`https://github.com/<you>/BombTracker-packs`) in **Settings › Packs ›
   Pack store**. The Store tab then reminds you that it is unofficial;
   **Use official** brings the official store back.
5. Open a pull request. The CI checks every pack the same way the app does
   (§11) and refuses any error. Once it is merged, the store is rebuilt and
   players see the new version.
