# Notifications

When a task comes to need you (its worker or reviewer is at a prompt, the
coordinator ran `bullpen ask`, or triage went to you), you get a native
notification, titled `bullpen · <repo>`: "BP-3 needs you: <the question>".
`bullpen config --notify all` also sends one when a task is ready ("BP-3 is ready:
<title>"), finished, or auto-accepted; `--notify off` sends none; `needs` is the
default. Each goes out once, when the task's status changes, and not while the
task's own pane or its coordinator's board has focus in Rex. When several tasks
come to need you at once (within 10 seconds of a notification for another), the
first is sent as usual and the rest wait for a 3-second lull, then go out as one:
"3 tasks need you: BP-3, BP-4, BP-5" (a single one goes out as it was). The
watcher sends it, on the round that types waiting news.

When pickup pauses because self-started tasks wait for you (see
[Pickup](backlog.md#pickup)), you get one: "Pickup paused: BP-140 and BP-141 wait for
you", once a pause, from the first one's pane, unless notify is `off`. So you do when
pickup has waited 30 minutes for a coordinator's brief: "Pickup waits for a brief for L7
(asked at 3:00 PM) ...", once an item.

Bullpen writes the notification (OSC 777) to the terminal of the task's pane, or of
its board, or its coordinator, when the task's has none (the chief's, while one runs:
[below](#while-a-chief-runs)), and Rex for Mac shows it:
clicking it opens that pane's tab. Turn on Settings > Notifications > System
Notifications > Terminal notifications in Rex for Mac. Each one, and why one wasn't
sent, is logged in `notify.log` beside the tasks.

## While a chief runs

While [the chief](chief.md) runs, each of these notifications (a task's, a burst's,
pickup's and a coordinator's held news) goes to the chief's pane instead, once, with the
same words, so clicking it opens the chief; the chief hears the same news in its digest.
None goes while the person is looking at the task's panes or its board, as without a
chief, nor while the chief's pane has focus in a session it shares with other panes (one
`chief up --here` made the chief, or a chief started again in a tab of the `chief`
session). The chief alone in its own `chief` session is never taken as looked at: Rex
says which pane has focus in each session, not which session the app shows (`rex client
inspect` lists the sessions a client has open, not the one in front), and a session of
one pane always has that pane focused. If the chief's pane is gone, or has no terminal,
they go as they do without a chief. `notify.log` says which: "sent to the chief's pane
<block>", or "not sent: the person is looking at the chief". The board, Mission's inbox
and the coordinators' panes show the work as ever, and don't need the chief to be up;
`off` still sends none.
