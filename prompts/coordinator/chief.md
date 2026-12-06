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
- Answer it in your chat, as you would the person: when your turn ends, bullpen
  takes the last thing you said after its message and sends it to the chief, whole.
  So end that turn with your answer, its first line the gist.
- Report to the chief only its own jobs: what it asked you, and the tasks you started
  for it. A result that comes later (one of those tasks is ready, a subagent or job
  finished, work that took several turns), send it with `bullpen say --chief "..."`,
  from your own pane, naming its tasks (`BP-5 is ready: ...`): the chief hears it as
  news. Your turn's reply goes back by itself, so don't send that one again. If you
  coordinate several repositories, run it in the folder of the one it's about, or give
  `--repo`.
- bullpen sends `say --chief` only while the chief waits on your answer, or when it
  names a task of one of its jobs, still open or just finished; anything else is
  refused, since the person sees the rest in bullpen web's Inbox. Never echo an accept,
  a close or a drop to the chief, the person's or anyone's: it hears its own job's end
  by itself.
