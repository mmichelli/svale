# Svale's design system

The clerk looks up from the room for a second at a time. Everything here
follows from that: how the room stands is said in colour and in large words,
what can be done stands in one place that never moves, and nothing is shown
that cannot be done now.

The way it works (one list of actions, a bar with its keys, a file for your own)
is shared with the sister apps Elg and Ekorn. The colours are the swallow's.

## Colour

| Used for | Light | Dark |
|---|---|---|
| ground | `#E1EBF4` | `#111827` |
| page: lists, fields | `#FFFFFF` | `#1C2739` |
| raised: the bar, menus | `#FFFFFF` | `#28354A` |
| ink | `#131C2B` | `#EEF3F9` |
| accent: the one likely button, links, where the keyboard is | `#1F4DA1` | `#A9C1F0` |

White never lies on nearly white: a page stands out from its ground, and a
field has an edge. A test holds every pair to a contrast of 4.5.

**How the room stands** has colours of its own, the same in light, dark and
every theme, and they are used for nothing else:

| | |
|---|---|
| on air | `#A8321A` |
| recess | `#F2C14E` |
| recording only, because the server is away | `#EE8A3C` |
| recording, where no server is chosen | `#1D5C57` |
| closed session | `#1B2F5B` |
| not started | `#98C4EA` |
| practice | violet, `#5B3F8C` |

Each state has a sign of its own too, for those who do not tell the colours
apart, and says for how long it has lasted.

*Use the computer's colours, or Svale's own* follows the desktop instead, and on
Omarchy its current theme.

## Type

One scale, each size 1.2 times the last: 14.17 (keys, times), 17 (what is read),
20.4 (a heading over a part), 29.4 (a page's title, the clock), 42.3 (how the room stands).
700 heads, 500 can be pressed, 400 reads. Ctrl and + or − makes everything
larger or smaller, and the computer's own text size is followed.

## The bar

- It stands along the bottom of every page, and everything done often is on it.
- **One button is filled**: the likely next thing. Before the meeting that is
  *Get ready*, then *Start the broadcast*, and on air it is the next item.
- Each button has its key beside it. In a narrow window the keys go and the names stay.
- What cannot be undone (*End the meeting*) is not on the bar, and asks first.
- Going off air is always one press. Going on air after a closed session asks first,
  and Enter means no.
- A button that can do nothing now is dimmed, not gone: the others keep their places.

## Never

What everybody's pages are filled with, and which tells nobody anything:

- a label over a heading, a badge beside it, help under it that it does not need;
- a coloured line along an edge, a box round what space already sets apart, a line
  between things except where the eye must follow a row across;
- a pill or a dot that says how something stands: it is said in words;
- an icon beside a word that says the same;
- round corners on what cannot be pressed;
- shadows, gradients, glows, glass, and what moves by itself;
- a dark ground for its own sake;
- grey or small words that matter;
- a number on something that has one of its own;
- capitals for a whole word, centred text, and words that sell.

A list like this does not make a page good. The question for each thing on a page
is whether anybody would miss it.

The clerk's window has its floating bar from the sister apps, with a shadow, since
it lies over what can be scrolled.

## The pages

All values are in `crates/relay/web/tokens.css`, all parts in `parts.css`, and
`pages.css` only says where parts stand. They are sent as one file, `app.css`.
**`/design` on any server shows every value and every part**, with the same styles
as the pages. A test in `pages.rs` refuses a size, a space or a colour that is not
in `tokens.css`; `tests/pages.mjs` checks that every part can be used by everybody.

### The grid

Every page has the same three columns with 32 px between them: a **margin** of
176 px for when and who (a date, a speaker, a time, what a field is called), the
**middle** for what, and a **side** of 384 px for what goes with it (the agenda
beside the picture, the coming meetings, the tools beside the text). Under 68 rem
the side goes below the middle, and on a phone there is one column. Lists inside
take the columns over (`subgrid`), so a date on the first page and a speaker in a
meeting begin at the same place. Nothing is placed anywhere else.

### Type on the pages

Schibsted Grotesk, in the web folder with its licence and the Sami letters. Sizes
are whole pixels on lines that are multiples of four. The title is four times the
text and there is little between them, so that it is seen at once which is which.
Weight, size and lead are one value and never set apart.

| | Large | Phone | Line | Weight | |
|---|---|---|---|---|---|
| `title` | 72 | 36 | 72 / 40 | 700 | the meeting, on the public's pages |
| `head` | 40 | 32 | 44 / 36 | 700 | the title of a page one works in |
| `caption` | 32 | 26 | 40 / 34 | 400 | what is said now |
| `heading` | 24 | 21 | 32 / 28 | 600 | over a section |
| `lead` | 24 | 20 | 32 / 28 | 400 | when and where, under a title |
| `said` | 21 | 18 | 32 / 28 | 400 | what was said |
| `text` | 18 | 18 | 28 | 400 | the rest |
| `name` | 18 | 18 | 24 | 600 | one thing in a list |
| `item` | 18 | 18 | 24 | 400 | a line in a list |
| `label` | 16 | 16 | 24 | 600 | what can be pressed, a field's name, who speaks |
| `meta` | 16 | 16 | 24 | 400 | how it stands, where a hit is from |
| `small` | 15 | 15 | 20 | 400 | a time, help, the foot |

No line of text is wider than 34 em, which is about 65 letters. Figures are as wide
as they are: this typeface's equally wide ones tear dates and times apart.

### Space

How far apart two things are says how much they have to do with each other.

| | Large | Phone | Between |
|---|---|---|---|
| `joined` | 4 | 4 | a name and the line that belongs to it |
| `close` | 8 | 8 | a label and its field, one button and the next |
| `inside` | 12 | 12 | the edge of a thing and what is in it |
| `apart` | 16 | 16 | one of a kind and the next, a heading and what it heads |
| `group` | 24 | 24 | one question or row and the next |
| `part` | 32 | 24 | columns, parts of one section |
| `section` | 48 | 36 | what came before and a heading |
| `page-end` | 72 | 40 | the band and the title; the end of the page |
| `chapter` | 96 | 56 | what came before and something else altogether |

1. The space inside a thing is less than the space round it.
2. A heading has three times as much over it as under it.
3. A part has no margin of its own. The place it stands in sets the gap.
4. On a phone only the large ones shrink. What is near stays as near.

### Shape and colour

The pages have the window's colours, so that the two are seen to be one thing: the
ground is the pale sky (`#E1EBF4`), what is written in is white on it with an edge,
and ink, link and the rust of what is on air are the same. Corners are round as in
the window: 8 px on what can be pressed or written in, 12 px on a picture or a sheet.
The likely next thing is filled, one in each part. What is now lies on the tint and
is heavier; it is never louder than the picture.

Colours are named by what they are for: `page`, `field`, `ink`, `soft`, `line`,
`edge`, `fill`, `link`, `tint`, `mark`, `warn`, `air`, `band`, `hall`, `now`. The band at the top
is white until the organisation chooses a colour; then the band takes it, and
`look.rs` works out button, link and tint from it, and the hall and what is lit in it.
`.block` and `.hall` put the same parts on those colours by giving the names other values. A logo of one's own stands before the
name; without one there is the name alone.

### What stands where

*The first page* opens with one meeting: the one that is on, with its picture, or
the next, with its agenda. Then search, what has been, and at the side what comes.

*A meeting* opens in the hall: a dim band in the organisation's colour, darkened, that holds
the title, the picture with the agenda beside it, and under the picture the meeting as one
line, each item as long as it took. The item that is on is lit in both. During the meeting
the newest line stands large in the hall under the picture, and on a phone it comes before
the agenda, so that the captions are near the picture. Under the hall, on the page, what was
said reads as minutes: when, who and what. Search and *Follow the text* stay in sight while
one reads; copying a link, the two downloads and reporting a mistake stand beside the note
on how far the text can be trusted. The picture goes along, small, while one reads.

*The clerk's page* opens with what waits for somebody. Lists are rows with one
action each. The transcript reads as text, and a name or a line is a field where one
presses. What is seldom needed is folded away. A colour or a logo is seen in the
public's own page before it is used. The same colour is behind the speaker's name
and the words of a pause in the video, unless the room's profile has pictures of its
own. Those words are still set in the computer's own typeface.

## Room

The agenda is what the clerk works with, and has most of the room. The picture,
the sound and the captions stand beside it to be glanced at. Up to 960 px wide,
which is half a screen, the picture goes and the rest stands in one column, so
that the window can be kept beside the minutes. The bar then has two rows, what
the room does above and the next item below, so that the item's name can be
read. The least is 640 by 600.

A change of item can be taken back for ten seconds, beside the heading and with
Ctrl+Z. What is said for a moment never covers the bar.

## What is promised

*Ready* is said only of what has been tried. Before a meeting is prepared the
window tells what is in place; once it is, each camera, the sound, the captions
and the server are shown as working or not. To have no server, or no camera, is
a choice and not a fault.

What the clerk has written is never written over by itself: a planned meeting
fills the form only while nobody has touched it, and otherwise asks.

## Actions

Everything the window can do has a name in one list, `crates/core/src/keys.rs`.
The buttons, the menu, the keys and the searchable list all come from it, and
so does what is offered now (`can`), so that every window agrees. To add one:
a line in `ACTIONS`, its Norwegian name in `nb.json`, and `commands::on`.

| Keys | |
|---|---|
| Ctrl+Shift+P | Show all commands. Typing also finds agenda items and people |
| Ctrl+1, Ctrl+2, Ctrl+3 | Start or go on, recess, close the meeting |
| Page Down, Page Up | Next item, one back. A presenter's clicker sends these |
| Ctrl+G, Ctrl+T | Go to an item, choose who is speaking |
| Ctrl+E | Change the agenda |
| Ctrl+Enter, F5 | Get ready, check that everything is ready |
| Ctrl+, | Room and server |

While a dialog is open the keys belong to it: Page Down in the agenda's text
does not move the meeting.

**Your own keys** are in `keymap.json` in Svale's data folder, written as in VS
Code. *Change the shortcuts* opens it, and a saved change works at once:

    [
      { "key": "f9", "command": "recess" },
      { "key": "ctrl+k ctrl+t", "command": "speaker" },
      { "key": "pagedown", "command": "-next" }
    ]

Later lines win. A `-` before a command lets go of that key. A key is one key,
or two after each other. A letter alone is for typing. If a line is wrong,
Svale says which, and the rest still works.

## The website

The site in `site/` is written by `web/build.py`: every page in English and
Norwegian from one description, with the sister sites' shapes and Svale's own
colours and typeface. Several pages, one for each thing Svale is for, and no
single long page. Only what has been tried is said to work, and what has not been
tried is said so in the same place. No cookies and nothing fetched from elsewhere.

**The swallow** is one character, drawn by `web/draw.py`, and the same in every
picture: turned three quarters, two dark eyes each with a white light, chestnut
on the forehead and the throat with a short dark bill between them, a dark band
across the breast, a cream belly, and a forked tail with white spots. Its head
runs on into its back and its bill points where it looks. At work it wears navy
headphones.

**Scenes** show the swallow doing the page's job in a nearly empty council
chamber: a panelled wall, a pale floor, one window on the fjord, a clock, the
chair's desk, a camera and a stool. Flat shapes, no outlines, fine detail only in
the few things that are there. No humans, no text, nobody looks at the viewer.
Evening is only a colour: the same room with a darker wall, and the bird as clear
as by day. Every scene is described in words for those who cannot see it.

**Pictures of Svale** are taken from the real programs by
`scripts/site-pictures.py`, never drawn: the window in the chamber and the
server's pages, in both languages, light and dark, wide and as narrow as a phone.
They film a drawn chamber, and the meetings and people are made up; the page
says so.
