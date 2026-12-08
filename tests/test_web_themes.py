"""bullpen web's themes: every theme has a block of tokens for each of its sides, the same
tokens in each, and its colours can be read on what they're drawn on and told apart. Read
from the files the program serves, over the socket in the test's own state folder."""

import itertools
import math
import re

from support import setUpModule, tearDownModule  # a temp folder for each module
from test_web import PAGE, WebCase

SIDES = ("light", "dark")
PLAIN = ("page", "side", "raised", "hover")
WASHES = ("amber-wash", "amber-fill", "red-wash", "red-fill")
# a pressed row: --press over each of what a row is drawn on
PRESSED = tuple(f"press {b}" for b in ("side", "sel", *WASHES))
CHIP = ("side", "sel", "amber-wash", "amber-fill", "press side", "press sel", "press amber-wash", "press amber-fill")
# text, and what it's on
TEXT = {
    "ink": (*PLAIN, "sel", "me", "coord", *WASHES, "green-fill", *PRESSED),
    "ink-2": (*PLAIN, "sel", "coord", "green-fill", *WASHES, *PRESSED),
    "ink-3": (*PLAIN, "green-fill"),  # on the strip, in a button that's off
    "code-fg": ("code-bg",),
    "amber": ("page", "raised", "amber-fill"),
    "amber-ink": (*CHIP, "page", "green-fill"),
    "red": ("page", "raised", "side", "hover", "red-fill"),
    "red-ink": (*CHIP, "red-fill", "green-fill"),
    "green": ("page", "raised"),
    "green-ink": (*CHIP, "page", "green-fill"),
    "blue": ("page",),
    "accent": ("page", "hover", "coord"),
    "on-primary": ("primary", "amber-ink"),
    "on-go": ("green", "red"),
    "page": ("ink",),  # a toast
}
# marks, bars, focus rings and the edges that say something, and what's beside them
DRAWN = {
    "ink-3": ("sel",),
    "ink-2": ("track",),
    "amber": ("side", "sel", "hover", *WASHES[:2], *PRESSED[:4]),
    "amber-edge": ("page", "raised", "side", "amber-wash", "amber-fill", "press amber-wash", "press amber-fill"),
    "red": ("sel", *WASHES[2:], "press side", "press red-wash", "press red-fill"),
    "green": ("side", "sel", "hover", "green-fill", "press side"),
    "blue": ("raised", "side", "sel", "hover", "blue-fill", "press side"),
    "accent": ("side", "raised", "sel", "green-fill", *WASHES, "press side"),
    "sel-edge": ("side", "sel", "hover"),
}
# the pairs of Bullpen's own two sides that are below, as they always were (what's off is faded there, not ink-3)
BELOW = {
    "light": {"ink-3/green-fill", "sel-edge/hover", "amber/page", "amber/raised", "amber/amber-fill", "ink-3/page", "ink-3/side", "ink-3/raised", "ink-3/hover", "amber-edge/page",
              "amber-edge/raised", "amber-edge/side", "amber-edge/amber-wash", "amber-edge/amber-fill",
              "amber-edge/press amber-wash", "amber-edge/press amber-fill", "sel-edge/side", "sel-edge/sel"},
    "dark": {"ink-3/green-fill", "sel-edge/hover", "ink-3/page", "ink-3/side", "ink-3/raised", "ink-3/hover", "ink-3/sel", "sel-edge/side", "sel-edge/sel",
             "ink-2/press sel", "amber-ink/press sel", "red-ink/press sel", "green-ink/press sel"},
}


def linear(v):
    return v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4


def contrast(a, b):
    x, y = (sum(w * linear(v / 255) for w, v in zip((.2126, .7152, .0722), c)) for c in (a, b))
    return (max(x, y) + .05) / (min(x, y) + .05)


def oklab(c):
    r, g, b = (linear(v / 255) for v in c)
    l, m, s = ((x * r + y * g + z * b) ** (1 / 3) for x, y, z in (
        (.4122214708, .5363325363, .0514459929), (.2119034982, .6806995451, .1073969566), (.0883024619, .2817188376, .6299787005)))
    return (.2104542553 * l + .793617785 * m - .0040720468 * s, 1.9779984951 * l - 2.428592205 * m + .4505937099 * s,
            .0259040371 * l + .7827717662 * m - .808675766 * s)


def colour(tokens, name):
    """A token as (r, g, b): "press side" is --press over --side."""
    if name.startswith("press "):
        *rgb, a = (float(v) for v in re.fullmatch(r"rgba\((.+)\)", tokens["press"])[1].split(","))
        return [x * a + y * (1 - a) for x, y in zip(rgb, colour(tokens, name[6:]))]
    h = tokens[name]
    assert re.fullmatch(r"#[0-9a-f]{6}", h), (name, h)
    return [int(h[i:i + 2], 16) for i in (1, 3, 5)]


class ThemesTest(WebCase):
    def setUp(self):
        super().setUp()
        self.serve()
        self.css = re.sub(r"/\*.*?\*/", "", self.request("/themes.css")[2].decode(), flags=re.S)
        self.blocks = {}  # (theme, side) -> its declarations
        for sel, body in re.findall(r"([^{}]+)\{([^{}]*)\}", self.css):
            at = re.search(r'\[data-colours="(\w+)"\]\[data-theme="(\w+)"\]$', sel.strip())
            if at:
                self.assertNotIn(at.groups(), self.blocks)
                pairs = re.findall(r"([\w-]+):\s*([^;]+);", body)
                names = [k for k, _ in pairs]
                self.assertEqual(len(names), len(set(names)), at.groups())
                self.blocks[at.groups()] = {k.removeprefix("--"): v for k, v in pairs}

    def test_every_theme_has_both_its_sides_with_the_same_tokens(self):
        listed = re.search(r"const THEMES = \[(.+?)\n\];", self.request("/themes.js")[2].decode(), re.S)[1]
        themes = dict(re.findall(r'\["(\w+)", "([^"]+)"\]', listed))
        self.assertEqual(next(iter(themes)), "bullpen")
        self.assertEqual(set(self.blocks), set(itertools.product(themes, SIDES)))
        # with nothing set, Bullpen's light side
        self.assertIn(':root, [data-colours="bullpen"][data-theme="light"] {', self.css)
        usual = set(self.blocks["bullpen", "light"])
        for (theme, side), tokens in self.blocks.items():
            self.assertEqual(set(tokens), usual, (theme, side))
            self.assertEqual(tokens["color-scheme"], side, theme)
        docs = (PAGE.parents[2] / "docs" / "web.md").read_text()
        for name in themes.values():
            self.assertIn(f"| {name} |", docs)

    def test_the_rules_use_the_tokens_and_no_colour_of_their_own(self):
        css = re.sub(r"/\*.*?\*/", "", self.request("/app.css")[2].decode(), flags=re.S)
        shared, rules = css.split("}", 1)
        self.assertIn(":root", shared)
        rules += "".join(re.sub(r"/\*.*?\*/", "", self.request(f"/{f}.css")[2].decode(), flags=re.S) for f in ("rows", "cards"))
        literal = [line.strip() for line in rules.splitlines() if re.search(r"#[0-9a-f]{3,8}\b|rgba?\(|hsl|oklch|color-mix", line, re.I)]
        self.assertEqual([x.split(" {")[0] for x in literal], [".screen.note"])  # on the terminal panel, no theme's
        used = set(re.findall(r"var\(--([\w-]+)", rules))
        tokens = set(self.blocks["bullpen", "light"]) | set(re.findall(r"--([\w-]+):", shared))
        self.assertEqual(used - tokens, {"side-w", "side-was", "spare", "bar"})  # lengths the scripts set
        self.assertEqual(tokens - used, {"color-scheme"})

    def test_each_colour_can_be_read_on_what_its_drawn_on(self):
        for (theme, side), tokens in self.blocks.items():
            least = 7 if theme == "contrast" else 4.5
            below = {}
            for table, need in ((TEXT, least), (DRAWN, 3)):
                for fg, bgs in table.items():
                    for bg in bgs:
                        c = contrast(colour(tokens, fg), colour(tokens, bg))
                        if c < need:
                            below[f"{fg}/{bg}"] = f"{c:.2f} < {need}"
            known = BELOW[side] if theme == "bullpen" else set()
            self.assertEqual(set(below), known, (theme, side, below))

    def test_what_means_something_is_told_apart(self):
        """Amber, red, green and blue from one another, from the accent (but Bullpen's, which
        is its blue) and from working's grey: in review and working are marks of one shape."""
        for (theme, side), tokens in self.blocks.items():
            names = ["amber", "red", "green", "blue", "ink-2"] + ["accent"] * (theme != "bullpen")
            for a, b in itertools.combinations(names, 2):
                if {a, b} != {"accent", "ink-2"}:
                    apart = math.dist(oklab(colour(tokens, a)), oklab(colour(tokens, b)))
                    self.assertGreater(apart, .11 if (a, b) == ("blue", "ink-2") else .08, (theme, side, a, b))
