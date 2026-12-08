# bullpen web's look

How [bullpen web](web.md)'s page draws what you act on: its buttons, the cards that ask,
the strip and the question it asks, and the rows of the sidebar and of Mission's Inbox.
It's the look called Blend, picked from a clickable prototype of five (BP-351): Quiet,
flat, its hierarchy from type and space and never a box in a box, with two parts of
Ledger, the permission card's command and warning as full-width bands, and the strip's
outlined box. The colours are the theme's tokens (`themes.css`), in its light side and its
dark ([Themes](web.md#themes)).

## Buttons

A button (`.btn`, `app.css`) has no border: a soft fill (`--hover`) and 8 px corners,
32 px tall (44 on a touch screen, where the strip and the header have them). Its kinds:

| Kind | Looks | For |
| --- | --- | --- |
| plain | the soft fill | most |
| `ghost` | no fill, the second ink | Diff, Tour, Cancel, `>_`, `⋯` |
| `danger` | ghost, in red ink; a red wash under the pointer | Drop |
| `go` | filled green | Accept, Close, a yes that isn't risky |
| `red` | filled red | a yes that is: Drop, Drop anyway, an accept with a risk |
| `primary` | filled with the ink | Resume, Start, Send |

One that's pressed (`>_` while the screen shows) has the fill and an edge. The pointer's
hover darkens it, only where there's a pointer that hovers (`(hover: hover) and (pointer:
fine)`), so a tap never leaves one looking hovered. A press scales it to 97%, at once
back; with reduced motion it doesn't move. Its colours don't fade: a theme picked shows at
once, everywhere.

## The strip and its question

The strip (`strip.js`) is a box of its own over the message box: raised, with a line for
its edge and 10 px corners. On its left is the task's mark and where it stands in a word
(Ready, Finished, In review, Stopped, Queued), then its row's words in the second ink (a
ready one's risk in its colour, its size, its pull request); on its right its buttons,
the one that moves it on last and filled: Diff and Tour ghost, Drop ghost in red, then
Accept (or Close, Resume, Start). A stopped task's edge is red. On a phone its words are
a line and its buttons the next, and with the keyboard up (little height) both share one
row, the words cut short first.

Accept and Drop ask first, in the board's words (`bullpen_core::confirm`), where the
button was (`confirm.js`): the strip's words become the question ("Accept and merge into
main?"), with the change's size after it, and its buttons Cancel and the verb. Its edge
turns green while it asks to accept; for a risky one (any drop, an accept with a risk:
checks failing, changes asked for, no review) it's red, on a red wash, its question in red ink and its yes red. It
fades in, rising a little (a fade alone with reduced motion). `esc` or Cancel puts the
buttons back and the keyboard where it was. A drop the worktree refuses asks again there,
to drop anyway, with the reason in place of the size.

In Mission's Inbox an accept or a close asks in its row, in place of the row's buttons.
Where the strip isn't there to ask in (the tour's Accept, at its end, with the drawer over
the strip; an Accept or a Drop anyway the chief asks for), the question is a card over the
page, as it always was. The keys are the same wherever it asks ([Keys](web.md#keys)).
