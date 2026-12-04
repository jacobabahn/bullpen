"""The guides in prompts/ name only commands and flags bullpen has, so what a coordinator,
worker, reviewer or chief is told to run never drifts from the program (docs/guide-audit.md)."""

import json
import re
import unittest

from support import setUpModule, tearDownModule, ROOT, BullpenTest  # a temp folder for each module

PROMPTS = ROOT / "prompts"
CALLER = r"(?:\bbullpen|\{bin\}|\{\{bullpen\}\})"
FENCE = re.compile(r"^```[a-z]*\n(.*?)^```", re.M | re.S)


def snippets(text):
    """The code a guide shows: each line of its fenced blocks, without a trailing comment,
    and outside them each indented line and each `span`."""
    for block in FENCE.findall(text):
        for line in block.splitlines():
            yield re.split(r"\s#\s", line)[0]
    rest = FENCE.sub("", text)
    yield from re.findall(r"^    (\S.*)$", rest, re.M)
    yield from re.findall(r"`([^`\n]+)`", rest)


def calls(text):
    """Each bullpen command the guide shows: its words up to the first flag, and its flags."""
    for snippet in snippets(text):
        for m in re.finditer(rf"{CALLER} ([a-z][\w-]*(?: [a-z][\w-]*)?)((?: [^;|]*)?)", snippet):
            words, rest = m.group(1).split(), m.group(2)
            yield words, re.findall(r"(?<![\w-])--[a-z][\w-]*", rest)


class PromptsTest(BullpenTest):
    def commands(self):
        return {c["name"] for c in json.loads(self.bp("_commands").stdout)}

    def help(self, words):
        return self.bp(*words, "--help").stdout

    def test_every_command_and_flag_a_guide_shows_is_bullpens(self):
        names, helps, bad = self.commands(), {}, []
        for path in sorted(PROMPTS.rglob("*.md")):
            for words, flags in calls(path.read_text()):
                if words[0] not in names:
                    bad.append(f"{path.relative_to(ROOT)}: no command `{words[0]}`")
                    continue
                cmd = words[:2] if words[0] == "chief" and len(words) > 1 else words[:1]
                text = helps.setdefault(tuple(cmd), self.help(cmd))
                bad += [f"{path.relative_to(ROOT)}: `bullpen {' '.join(cmd)}` has no {f}" for f in flags
                        if not re.search(rf"(?<![\w-]){f}(?![\w-])", text)]
        self.assertEqual(bad, [])

    def test_the_lint_finds_what_it_looks_for(self):
        text = ("Run `bullpen later L7 --skip \"why\"`.\n\n```sh\nbullpen tell BP-3 --now \"...\"  # `--x` no\n```\n\n"
                "    {bin} finish {id} --keep-branch\n")
        self.assertEqual(list(calls(text)),
                         [(["tell"], ["--now"]), (["finish"], ["--keep-branch"]), (["later"], ["--skip"])])


if __name__ == "__main__":
    unittest.main()
