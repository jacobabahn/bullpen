// bullpen's news in a chat: a line to a row, its mark, repository, links, details and paths, a coordinator's message to the chief as a quote, a line that doesn't parse, and what a copy gets.
"use strict";
const { withChief, iso } = require("./data.js");

const WIDE = { width: 1600, height: 900 };
const PATH = "/home/me/.local/state/bullpen/repos/bullpen/briefs/BP-26.review-2.findings.md";
const LONG = Array.from({ length: 12 }, (_, i) => `Line ${i + 1} of what c1 says, which goes on for long enough to wrap where the column is narrow.`).join(" ");
const DIGEST = [
  "news from 2 repositories since 6:54 PM:",
  "bullpen: BP-30 accepted (merged PR #144, rebase)",
  "bullpen: After BP-30: BP-34 left alone (no overlap).",
  `bullpen: BP-26 is ready: The sidebar's rows, but review still asks for changes after 2 rounds: findings in ${PATH}; risk: medium · 593 lines in 9 files`,
  `orchard: c1 sent the chief: ${LONG}`,
  "  and a line after it",
  "  (3 more lines; the whole reply: `bullpen chief replies R3`)",
  "orchard: OR-12 started (OR-11 was accepted)",
  "orchard: OR-12 is at a permission prompt: Allow rm?",
  "orchard: a line of a shape nobody knows",
].join("\n");
const ONE = "news from 1 repository since 7:00 PM:\nbullpen: BP-34 started\nbullpen: BP-33 needs the person: which folder?";

const chief = (text, more = {}) => ({ size: WIDE, fleet: withChief("idle"), storage: { mode: JSON.stringify("chief") }, stage: { chiefChat: [{ id: "n", kind: "news", at: iso(3), text }] }, ...more });
const rowsOf = () => [...document.querySelectorAll("#chief-col .news .nl, .news .nl")].filter((el, i, all) => all.indexOf(el) === i).map((el) => ({
  kind: el.className.replace(/^nl | long$/g, ""), repo: el.querySelector(".repo")?.textContent || "", words: el.querySelector(".words, .who")?.textContent || "",
  details: [...el.querySelectorAll(".dt > span")].map((d) => d.textContent), links: [...el.querySelectorAll("a.id")].map((a) => a.getAttribute("href")) }));
const copyOf = (sel) => {
  const r = document.createRange();
  if (sel) r.selectNodeContents(document.querySelector(sel));
  getSelection().removeAllRanges();
  getSelection().addRange(r);
  const dt = new DataTransfer();
  document.dispatchEvent(new ClipboardEvent("copy", { clipboardData: dt, bubbles: true, cancelable: true }));
  return dt.getData("text/plain");
};

module.exports = {
  "A digest from several repositories: a row a line, each with its repository, its mark, its task's link and its details": async (t) => {
    const v = await t.open("#mission", chief(DIGEST));
    await v.sees("drawn", () => document.querySelectorAll(".news .nl").length, 7);
    t.is("the heading", await v.text(".news .nh"), "bullpennews from 2 repositories since 6:54 PM");
    t.is("the rows", await v.run(rowsOf), [
      { kind: "k-done", repo: "bullpen", words: "BP-30 accepted", details: ["merged PR #144, rebase"], links: ["#bullpen/BP-30"] },
      { kind: "k-plain", repo: "bullpen", words: "After BP-30: BP-34 left alone.", details: ["no overlap"], links: ["#bullpen/BP-30", "#bullpen/BP-34"] },
      { kind: "k-needs", repo: "bullpen", words: "BP-26 is ready: The sidebar's rows, but review still asks for changes after 2 rounds",
        details: ["findings in BP-26.review-2.findings.md", "risk: medium · 593 lines in 9 files"], links: ["#bullpen/BP-26"] },
      { kind: "quote", repo: "orchard", words: "c1 to the chief", details: ["3 more lines; the whole reply: bullpen chief replies R3"], links: [] },
      { kind: "k-started", repo: "orchard", words: "OR-12 started", details: ["OR-11 was accepted"], links: ["#orchard/OR-12"] },
      { kind: "k-needs", repo: "orchard", words: "OR-12 is at a permission prompt: Allow rm?", details: [], links: ["#orchard/OR-12"] },
      { kind: "k-plain", repo: "orchard", words: "a line of a shape nobody knows", details: [], links: [] },
    ]);
    t.is("the words in the page's text face, a path in the monospace one", await v.run(() => {
      const face = (s) => getComputedStyle(document.querySelector(s)).fontFamily.includes("monospace");
      return [face(".news .words"), face(".news .path")];
    }), [false, true]);
    t.is("a path's whole is its tooltip", await v.run(() => document.querySelector(".news .path").title), PATH);
    await v.click(".news a.id >> nth=3");
    await v.sees("its link opens it", () => location.hash, "#bullpen/BP-26");
  },

  "A digest from one repository names it in its heading, and its rows have no tag": async (t) => {
    const v = await t.open("#mission", chief(ONE));
    await v.sees("drawn", () => document.querySelectorAll(".news .nl").length, 2);
    t.is("the heading", await v.text(".news .nh"), "bullpennews from bullpen since 7:00 PM");
    t.is("no tags", await v.run(() => document.querySelectorAll(".news .repo").length), 0);
    t.is("the marks", await v.run(() => [...document.querySelectorAll(".news .nl")].map((el) => el.className)), ["nl k-started", "nl k-needs"]);
  },

  "A news line in a coordinator's chat is one row, bullpen's, its task a link and its following lines under it": async (t) => {
    const v = await t.open("#bullpen/c4", { chat: [{ id: "n", kind: "news", at: iso(3), task: "BP-26", text: "BP-26 is ready: Board polish (1 commit, local branch); risk: low\n  a line of its own" }] });
    t.is("its row", await v.run(() => {
      const el = document.querySelector("#col .news");
      return [el.querySelectorAll(".nl").length, el.querySelector(".from").textContent, el.querySelector(".words").textContent,
        [...el.querySelectorAll(".dt > span")].map((d) => d.textContent), el.querySelector(".nmore").textContent, el.querySelector(".nl").className];
    }), [1, "bullpen", "BP-26 is ready: Board polish", ["1 commit, local branch", "risk: low"], "a line of its own", "nl k-ready"]);
  },

  "A digest from several repositories is headed as several, whatever their names": async (t) => {
    const f = withChief("idle");
    f.repos[1].name = "my app";
    const v = await t.open("#mission", chief("news from 2 repositories since 6:54 PM:\nmy app: OR-12 started\nbullpen: BP-34 started", { fleet: f }));
    await v.sees("drawn", () => document.querySelectorAll(".news .nl").length, 2);
    t.is("the heading", await v.text(".news .nh"), "bullpennews from 2 repositories since 6:54 PM");
    t.is("the rows", await v.run(rowsOf), [
      { kind: "k-started", repo: "my app", words: "OR-12 started", details: [], links: ["#my%20app/OR-12"] },
      { kind: "k-started", repo: "bullpen", words: "BP-34 started", details: [], links: ["#bullpen/BP-34"] },
    ]);
  },

  "A coordinator's message to the chief is clamped, and more opens it, kept over a redraw": async (t) => {
    const v = await t.open("#mission", chief(DIGEST));
    const quote = () => {
      const q = document.querySelector(".news .quote"), said = q.querySelector(".said"), more = q.querySelector(".more");
      return { cut: said.scrollHeight > said.clientHeight + 1, more: getComputedStyle(more).display !== "none" ? more.textContent : "" };
    };
    await v.sees("clamped, with more", quote, { cut: true, more: "more" });
    t.is("its text, whole, in the text face", await v.run(() => {
      const said = document.querySelector(".news .quote .said");
      return [said.textContent.startsWith("Line 1 of") && said.textContent.endsWith("and a line after it"), getComputedStyle(said).fontFamily.includes("monospace")];
    }), [true, false]);
    await v.click(".news .quote .more");
    await v.sees("opened", quote, { cut: false, more: "less" });
    await v.send("chat", { items: [{ id: "m", kind: "said", html: "<p>x</p>" }] });
    await v.sees("still open over a redraw", quote, { cut: false, more: "less" });
    await v.click(".news .quote .more");
    await v.sees("clamped again", quote, { cut: true, more: "more" });
  },

  "A short message to the chief has no more": async (t) => {
    const v = await t.open("#mission", chief("news from 1 repository since 7:00 PM:\norchard: c1 answered the chief: Done."));
    await v.sees("drawn", () => !!document.querySelector(".news .quote .said"), true);
    await v.settle();
    t.is("no more", await v.run(() => getComputedStyle(document.querySelector(".news .quote .more")).display), "none");
  },

  "Copying a card gives its text as it came: whole lines and whole paths": async (t) => {
    const v = await t.open("#mission", chief(DIGEST));
    await v.sees("drawn", () => document.querySelectorAll(".news .nl").length, 7);
    t.is("the whole card", await v.run(copyOf, ".news"), DIGEST);
    t.is("a path alone", await v.run(copyOf, ".news .path"), PATH);
    t.is("a row and part of the next", await v.run(() => {
      const [a, b] = document.querySelectorAll(".news .nl"), r = document.createRange();
      r.setStart(a.querySelector(".words a").firstChild, 2);
      r.setEnd(b.querySelector(".words").lastChild, 3);
      getSelection().removeAllRanges();
      getSelection().addRange(r);
      const dt = new DataTransfer();
      document.dispatchEvent(new ClipboardEvent("copy", { clipboardData: dt, bubbles: true, cancelable: true }));
      return dt.getData("text/plain");
    }), DIGEST.split("\n").slice(1, 3).join("\n"));
  },

  "A card fits the chief's narrow column and a phone, in either theme": async (t) => {
    for (const [size, theme] of [[{ width: 1280, height: 820 }, "dark"], ["phone", "light"]]) {
      const v = await t.open("#mission", { ...chief(DIGEST), size, theme });
      await v.sees("drawn", () => document.querySelectorAll(".news .nl").length > 0, true);
      t.is(`nothing past its edge, ${JSON.stringify(size)} ${theme}`, await v.run(() => {
        const card = document.querySelector(".news"), box = card.getBoundingClientRect();
        return [...card.querySelectorAll("*")].filter((el) => el.getBoundingClientRect().right > box.right + 1).length;
      }), 0);
    }
  },
};
