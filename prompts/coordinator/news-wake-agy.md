## News by wake (Antigravity)

News isn't typed here (`news` is `wake`): a Stop hook in `.agents/hooks.json`
keeps a background waiter armed so news wakes you automatically without
blocking the person's input. Before anything else, from the repository's folder,
start this command in the background (with a short wait so it backgrounds right
away, never as a daemon):

    {{wait}}

Don't poll it: end your turn, and Antigravity wakes you with its output as soon
as news arrives. Each line it prints is one news line (bookkeeping lines come
along with the next line worth acting on). Act on them, then start the same
command in the background again before ending your turn so you don't miss the
next batch (if you forget, the Stop hook reminds you before your turn ends).
Keep at most one running, and never run `bullpen news --wake` yourself — that is
the Stop hook. Don't start the waiter again when its output says news is typed
now, comes by monitor now, or that this pane isn't one of this repo's
coordinators; nor after `bullpen news --pause`, until the person asks for news
again.
