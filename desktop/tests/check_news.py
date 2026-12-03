"""A chat's items as the page draws them, checked headless against the stand-in (check.py runs
these): bullpen's news as a card (its box, its task's mark, "bullpen", the first line linking
to the task's chat, the lines after it in the monospace face), in light and dark; and the other
kinds lanternroom/c1's chat has (a pasted text's chip, the line under a chat found by its
title, an error, a question answered, a tool line still running).
"""

from headless import by_key, check, own_standin, run, under

THEMES = {
    "light": {"side": "#f0f2eeff", "line": "#dfe3ddff", "ink": "#1b211eff", "ink2": "#56615bff", "ink3": "#8b958fff",
              "red_fill": "#fde8e3ff"},
    "dark": {"side": "#1d221fff", "line": "#2d3430ff", "ink": "#e5eae6ff", "ink2": "#a3ada7ff", "ink3": "#6f7a74ff",
             "red_fill": "#3a201bff"},
}


def part(tree, item, key):
    found = [e for e in under(tree, item) if e.get("key") == key]
    return found[0] if found else None


def news_card(tmp, theme):
    name = f"news_{theme}"
    events = [
        {"t": 0.5, "type": "tap", "key": "row/lanternroom/c1", "wait_s": 5},
        {"t": 1.6, "type": "mark", "name": "chat"},
        {"t": 1.7, "type": "move", "key": "item/news1"},
        {"t": 2.0, "type": "move", "key": "news/first"},
        {"t": 2.3, "type": "mark", "name": "hover"},
        {"t": 2.4, "type": "tap", "key": "news/first", "wait_s": 5},
        {"t": 3.4, "type": "mark", "name": "end"},
    ]
    port, log, standin = own_standin(tmp, name)
    try:
        chat, hover, end, _ = run(port, tmp, name, events + [{"t": 3.5, "type": "mark", "name": "last"}], theme,
                                  ["chat", "hover", "end"])
    finally:
        standin.kill()
        standin.wait()
        log.close()
    c = THEMES[theme]
    keys = by_key(chat)
    card = keys["item/news1"]
    check(f"{theme}: news is a rounded card on the sidebar's colour with a line around it, padded 8x12",
          card.get("fill") == c["side"] and card.get("borderColor") == c["line"] and card.get("radius") == 12)
    mark = part(chat, "item/news1", "news/mark")
    first = part(chat, "item/news1", "news/first")
    check(f"{theme}: its mark is the named task's own, 13 pt, at its top left",
          mark is not None and mark["label"] == "stopped" and mark["rect"][2:] == [13, 13]
          and mark["rect"][0] == card["rect"][0] + 13 and mark["rect"][1] > card["rect"][1] + 9 and mark["rect"][1] < first["rect"][1] + 6)
    check(f"{theme}: it says bullpen, then its first line, in ink, as a link to its task",
          first["text"] == "bullpen LR-4 stopped: its agent exited." and first.get("role") == "link"
          and first.get("color") == c["ink"] and first["rect"][0] > mark["rect"][0] + 13)
    more = part(chat, "item/news2", "news/more")
    check(f"{theme}: news with several lines has the rest under its first, in the monospace face",
          more is not None and more["text"] == "-Ask first.\n+Ask before you merge."
          and more["rect"][1] > part(chat, "item/news2", "news/first")["rect"][1] and more.get("color") == c["ink2"])
    lone = part(chat, "item/news3", "news/first")
    check(f"{theme}: news naming no task is marked done and links nowhere, in the quieter ink",
          part(chat, "item/news3", "news/mark")["label"] == "done" and lone.get("role") != "link"
          and lone.get("color") == c["ink2"] and part(chat, "item/news3", "news/more") is None)
    check(f"{theme}: the link takes a hand under the pointer",
          part(hover, "item/news1", "news/first").get("cursor") == "pointer")
    check(f"{theme}: pressing it opens the task's chat, as its row does",
          by_key(end)["head/under"]["text"].startswith("LR-4 · Stopped"))
    return chat


def other_kinds(chat, theme):
    c = THEMES[theme]
    keys = by_key(chat)
    chip = part(chat, "item/paste1", "paste")
    check(f"{theme}: a pasted text is a chip saying its lines, with its first line",
          chip is not None and part(chat, "item/paste1", "paste/what")["text"] == "Pasted text, 2 lines"
          and "row,variety" in [e.get("text") for e in under(chat, "item/paste1")])
    check(f"{theme}: a chat found by its title says so under its first item",
          keys["chat/source"]["text"].startswith("Found by its title")
          and keys["chat/source"]["rect"][1] > keys["item/news1"]["rect"][1]
          and keys["chat/source"]["rect"][1] < keys["item/news2"]["rect"][1])
    err = [e for e in under(chat, "item/err1") if e.get("fill") == c["red_fill"]]
    check(f"{theme}: an error is on the red fill", bool(err))
    check(f"{theme}: a question answered is a card saying who asked, its answer chosen",
          part(chat, "item/ask1", "question/head")["text"] == "c1 asked"
          and [e["label"] for e in under(chat, "item/ask1") if (e.get("key") or "").startswith("question/option")]
          == ["The porch: chosen", "The hall"])
    took = part(chat, "item/tools2", "line/took")
    check(f"{theme}: a tool line still running says what it does and how long it took",
          by_key(chat)["item/tools2"] and took is not None and took["text"] == "3 s"
          and "Running make" in [e.get("text") for e in under(chat, "item/tools2")])


def news(tmp):
    for theme in THEMES:
        other_kinds(news_card(tmp, theme), theme)
