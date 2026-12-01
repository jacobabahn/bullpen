## News by wake

News isn't typed here (`news` is `wake`): you wait for it with a command that ends when
it comes, which wakes you. Before anything else, start it in the background (with a short
wait, so that it's in the background at once, and not as a daemon):

    {{wait}}

Don't poll it: end your turn. What it prints is your news, as bullpen says it, not the
person's words (lines that wouldn't wake you come along with the next that does). Act on
it, then start the same command again before you end your turn; if you forget, a hook of
bullpen's says so. Keep one running, and don't start it again when it says not to, or
after `bullpen news --pause` until the person asks for news again.
