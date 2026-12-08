"""Scroll bars and the chat's end, checked headless against the stand-in (check.py runs these):
a box's thumb shows only while it's scrolled by hand and goes a second after, in `--ink-2` at
45% light and dark; a scroll the app makes (a chat opening at its end, or following its box as
it grows) shows none; and a chat at its end stays there while ⇧⏎ grows the message box.
"""

from headless import by_key, check, run

THUMB = {"light": "#56615b73", "dark": "#a3ada773"}


def thumb_in(tree, key):
    keys = by_key(tree)
    box = next((e for k, e in keys.items() if k == key or k.startswith(key)), None)
    if not box:
        return None
    x, y, w, h = box["rect"]
    return next((e for e in tree["elements"] if e.get("key") == "thumb" and x <= e["rect"][0] < x + w and y - 1 <= e["rect"][1] < y + h), None)


def shown(tree, key):
    t = thumb_in(tree, key)
    return t is not None and t.get("opacity", 1.0) > 0.9


def hidden(tree, key):
    t = thumb_in(tree, key)
    return t is None or t.get("opacity", 1.0) < 0.01


def gap(tree):
    keys = by_key(tree)
    view = next(e for k, e in keys.items() if k.startswith("chat/scroll/"))["rect"]
    items = keys["chat/items"]["rect"]
    return view[1] + view[3] - (items[1] + items[3]), view[3]


def bars(port, tmp):
    lines = []
    for n, word in enumerate(["one", "two", "three", "four", "five"]):
        lines.append({"t": 4.4 + n * 0.2, "type": "type", "text": word})
        lines.append({"t": 4.5 + n * 0.2, "type": "key", "name": "Enter", "shift": True})
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/c1", "wait_s": 5},
        {"t": 1.5, "type": "mark", "name": "opened"},
        {"t": 1.6, "type": "wheel", "key": "chat/items", "dy": 200},
        {"t": 1.8, "type": "mark", "name": "wheeled"},
        {"t": 3.2, "type": "mark", "name": "rested"},
        {"t": 3.3, "type": "wheel", "key": "chat/items", "dy": -4000},
        {"t": 4.3, "type": "mark", "name": "end"},
        *lines,
        {"t": 5.6, "type": "mark", "name": "grown"},
        {"t": 5.7, "type": "wheel", "key": "side/scroll", "dy": -200},
        {"t": 5.9, "type": "mark", "name": "side"},
    ]
    opened, wheeled, rested, end, grown, side, _ = run(port, tmp, "bars", events, "light", ["opened", "wheeled", "rested", "end", "grown", "side"])
    check("a chat opened at its end shows no scroll bar, nor the sidebar's",
          hidden(opened, "chat/scroll/") and hidden(opened, "side/scroll"))
    check("scrolled by hand, its thumb shows, in --ink-2 at 45%",
          shown(wheeled, "chat/scroll/") and thumb_in(wheeled, "chat/scroll/")["fill"] == THUMB["light"] and hidden(wheeled, "side/scroll"))
    check("a second after it stops, the thumb goes", hidden(rested, "chat/scroll/"))
    (before, tall), (after, short) = gap(end), gap(grown)
    check("a chat at its end stays there as ⇧⏎ grows the message box, showing no bar",
          short < tall - 40 and abs(before - after) <= 1.0 and hidden(grown, "chat/scroll/"))
    check("the sidebar's list has the same thumb", shown(side, "side/scroll") and thumb_in(side, "side/scroll")["fill"] == THUMB["light"])
    events = [{"t": 0.8, "type": "wheel", "key": "side/scroll", "dy": -200}, {"t": 1.0, "type": "mark", "name": "side"}]
    side, _ = run(port, tmp, "bars_dark", events, "dark", ["side"])
    check("dark: the thumb is the dark side's --ink-2 at 45%",
          shown(side, "side/scroll") and thumb_in(side, "side/scroll")["fill"] == THUMB["dark"])
