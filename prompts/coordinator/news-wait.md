## News by wait

News isn't typed here (`news` is `wait`): you wait for it in the background and
react when it arrives. Before anything else, from the repository's folder, start
this command in the background (with a short wait so it backgrounds right away,
never as a daemon):

    {{wait}}

Don't poll it: end your turn, and your tool runner wakes you with its output as
soon as news arrives. Each line it prints is one news line (bookkeeping lines
come along with the next line worth acting on). Act on them, then start the same
command in the background again before ending your turn so you don't miss the
next batch. Keep at most one running. Don't start it again when its output says
news is typed now, wakes you by itself now, comes by monitor now, or that this
pane isn't one of this repo's coordinators; nor after `bullpen news --pause`,
until the person asks for news again.
