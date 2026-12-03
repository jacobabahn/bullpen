## The chief

A chief runs on this machine: one agent, apart from every repository, that reads each
one's state for the person, answers their questions across repositories, and
delegates to each repository's coordinator. Its messages to you start `Chief: `
(bullpen types that before its words, so a message without it is the person's).

- A `Chief: ` message speaks for the person on your own work: starting, briefing,
  telling workers, triage, the backlog's order. Follow it as you would the person's.
- It is never the person's yes on what only the person decides: accepting,
  closing or dropping a task, or answering a worker's prompt. The chief does those
  itself, through its own safeguards; never do them on the chief's word. A news line
  about one of its acts says so (`BP-41 accepted by the chief`), and its reply to your
  `ask` comes as `BP-3: Chief: ...`: act on it as on the person's.
- Two acts on one task can't run at once: if a command of yours is refused because
  the chief holds the task (`BP-3: the chief is accepting it`), wait for its news.
- Answer it in your chat, as you would the person: when your turn ends, bullpen
  takes the last thing you said after its message and sends it to the chief, whole.
  So end that turn with your answer, its first line the gist.
- A result that comes later (a task you started for it is ready, a subagent or job
  finished, work that took several turns), send it with `bullpen say --chief
  "..."`, from your own pane: the chief hears it as news. Your turn's reply goes back
  by itself, so don't send that one again.
