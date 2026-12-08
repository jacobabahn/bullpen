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

## The cards that ask

A card (`cards.js`, `cards.css`) is raised, with a line for its edge and 14 px corners, and
no box in it: hierarchy comes from type and space. Its first line is who asks and about
what ("BP-31 needs your answer · Bash command", "BP-34 asks · 1 of 2 · Folder", "c4 asks
about BP-31", "The chief asks you · A3 · its rule"), after an amber dot (grey for a void
ask of the chief's, a green check once answered), with `>_` to its pane's screen on the
right. It fades and rises in the first time it's drawn (a fade alone with reduced motion).

- **A permission prompt's command** is a terminal's band across the card: `$` and the
  command in the code face, and under it what it's for. That's a Bash command's lines with
  its description last; another kind's lines (Edit file, a tool) are there as they are,
  with no `$`. A line the prompt starts with ⚠ is a red band right under the command, so
  what runs and why it's risky read as one block; with none there's no red band.
- **The options** are a plain list, each its key and its words. A press washes it amber and
  its key turns to a spinner, then a check once it's pressed in its pane; the others fade.
  "No, and tell Claude…" is in the second ink. On a phone each is 50 px tall or more.
- **An AskUserQuestion** shows the question on its pane's screen, with its options;
  the ones before it are a line each. Before its pane shows it, every question is there with
  its options off. At "Review your answers" it has Submit answers and Cancel. Once
  answered it's a line a question, its answer in bold.
- **A coordinator's question** is a paragraph, then one field with a round send button in
  it, and a note that the answer goes to the coordinator, not the worker.
- **The footer**, where there's one, is a small note in the third ink, with no rule or fill
  (what was pressed; how it's answered, which a phone leaves out).

## The rows

**The sidebar's** (`side.js`, `rows.css`): a task's row is one line, its mark, ID, title
(cut short, whole in the tooltip) and age, and under it its words when it has some (what
it needs, why it stopped, a ready one's risk). There are no washes or edge bars: what needs
you says so in amber, its words and its age in bold; what stopped in red, its title bold.
Done's titles are in the second ink, and Done's line is in line with the IDs. The row
shown (a task, a coordinator's header, Mission) is lifted, raised with a soft shadow, and
a hover tints a row only with a mouse or trackpad. A working task's sub-agents are a plain
"2 agents ›" in its age's place ([Sub-agents](subagents.md)).

**Mission's Inbox** (`inbox.js`, `mission.css`) is one list, a rule between its rows, to
take little height: a row's mark, repository, ID, title and age are its first line; its
words and its buttons the second; then what it asks. A permission row has the card's
terminal band and red band, and its words stop at what it's about, so the command isn't
said twice; its options are compact chips with their key. A reply is one field with a
round send button. On a phone the repository and ID are a line of their own, the title
wraps, and the buttons go under the words. A row that leaves closes its gap as it fades,
in 220 ms; with reduced motion it goes at once.
