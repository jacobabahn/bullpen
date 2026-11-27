Claude Code asking with AskUserQuestion, as `rex capture` showed it in a real pane
(task W0 of docs/prd/web.md, Claude Code 2.1.332, 80×24): each file is the screen after
a step, `<case>-<n>-<what happened>.txt`. `1q` asks one question (`2` answers it), `2q`
two (`3`, then `1`, then `1` on "Review your answers"), `multi` a multiple-choice one.
tests/test_web_act.py serves them from the fake rex.
