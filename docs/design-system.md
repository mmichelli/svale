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

## No ornament

Nothing is there only to look designed. No coloured line along the side, top or
bottom of something to mark it, no stripes, gradients, glows or glass, no labels
in capitals over a heading, no arrows after a link. What is chosen, or is now, is
filled with one plain colour and set in bold. A thin line may part the rows of a
list.

## The pages

The typeface is Schibsted Grotesk, in the web folder with its licence, with the
Sami letters. Text is 400, what can be pressed 500 or 600, headings 600 to 750.
Sizes go from 15 px for what is said in passing, by 17 for text, 19 for what was
said in a meeting and 24 for a heading, to the name of the next meeting.

The municipality's colour is the band at the top and the button that matters,
the same by day and by night. The bird is cut out with a white edge; a logo of
one's own stands on white. The rust of the throat means on air, or that
something is late or cancelled.

*The first page* opens with one meeting on the dark stage: the one that is on,
with its picture, or the next, with its agenda. Under it is search, what has
been, and at the side what comes.

*A meeting* has the picture and the agenda side by side on the same stage,
before, during and afterwards. What was said reads as minutes under it: who and
when in the margin, the text in one column of at most 38rem. The picture goes
along, small, while one reads. During the meeting the newest line is large and
on top. On a phone the agenda gives way, so that the captions are near the picture.

*The clerk's page* opens with what waits for somebody. Lists are rows with one
action each. The transcript reads as text, and a name or a line is a field where
one presses. What is seldom needed is folded away. A colour or a logo is seen in
the public's own page before it is used. The same colour is behind the speaker's
name and the words of a pause in the video, unless the room's profile has
pictures of its own.

Icons are lines, in `icons.svg`, and only on what can be pressed or is done.

## Room

The agenda is what the clerk works with, and has most of the room. The picture,
the sound and the captions stand beside it to be glanced at. Up to 960 px wide,
which is half a screen, the picture goes and the rest stands in one column, so
that the window can be kept beside the minutes. The least is 640 by 600.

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
