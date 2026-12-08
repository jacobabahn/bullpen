// bullpen's news in a chat, a line to a row: the shapes of the lines news writes (cli/src/news/), each row drawn from them,
// a coordinator's message to the chief as a quote, and the copy of a card, which gives the text as it came.
"use strict";

const NEWS = {
  heading: /^news from (\d+) repositor(?:y|ies) since (.+):$/,
  repoLine: /^(.+?): (.*)$/,
  task: /\b[A-Z]+-\d+\b/g,
  lead: /^(?:For the coordinator: |After [A-Z]+-\d+: )?[A-Z]+-\d+\b|^c\d+ /,
  quote: /^(c\d+) (sent|answered) the chief: (.*)$/,
  quoteNote: /^\(.*`bullpen chief replies R\d+`\)$/,
  risk: /; (risk: [^;]*)$/,
  findings: /: findings in (\S+)$/,
  facts: / \(([^()]*)\)(?=\.?$|, but )/,
  diff: /^(?:--- |\+\+\+ |@@ )/,
  inline: /(`[^`\n]+`)|(?<![\w.~:/-])((?:~|\/)[\w.@+~-]*(?:\/[\w.@+~-]+)+)/g,
  kinds: [
    ["needs", /needs the person|asks for changes|is blocked at a prompt|is at a [\w ]*prompt|^For the coordinator:/],
    ["ready", /^[A-Z]+-\d+ is ready\b/],
    ["done", /^[A-Z]+-\d+ (?:accepted|finished|closed|approved by review\b.*\bauto-accepted)\b/],
    ["started", /^[A-Z]+-\d+ (?:started|is working again)\b/],
  ],
};
const NEWS_MARKS = { needs: "needs", ready: "ready", done: "finished", started: "working", plain: "done" };
const newsOpen = new Set();
const newsLong = new Set();

function newsShape(text) {
  const [first, ...rest] = text.split("\n");
  const head = NEWS.heading.exec(first);
  if (!head) return { head: null, entries: [{ repo: null, line: first, more: rest.map((l) => l.replace(/^  /, "")), raw: [first, ...rest] }] };
  const entries = [];
  for (const l of rest) {
    const m = NEWS.repoLine.exec(l);
    if ((l.startsWith("  ") || l === "") && entries.length) {
      if (l) entries[entries.length - 1].more.push(l.slice(2));
      entries[entries.length - 1].raw.push(l);
    } else entries.push({ repo: m ? m[1] : null, line: m ? m[2] : l, more: [], raw: [l] });
  }
  return { head: { raw: first, n: Number(head[1]), since: head[2] }, entries };
}

function newsLine(line) {
  const q = NEWS.quote.exec(line);
  if (q) return { kind: "quote", who: q[1], said: q[3] };
  if (!NEWS.lead.test(line)) return { kind: null, words: line, details: [] };
  let words = line;
  const details = [], cut = (re, put) => {
    const m = re.exec(words);
    if (m) {
      words = words.slice(0, m.index) + words.slice(m.index + m[0].length);
      put(m[1]);
    }
  };
  cut(NEWS.risk, (r) => details.push(r));
  cut(NEWS.findings, (p) => details.unshift(`findings in ${p}`));
  cut(NEWS.facts, (f) => details.unshift(f));
  const kind = (NEWS.kinds.find(([, re]) => re.test(line)) || ["plain"])[0];
  return { kind, words, details };
}

function newsInline(text, repo) {
  const out = [];
  let at = 0;
  for (const m of text.matchAll(NEWS.inline)) {
    out.push(...newsIds(text.slice(at, m.index), repo));
    if (m[1]) out.push(h("code", { "data-copy": m[1] }, m[1].slice(1, -1)));
    else out.push(h("span", { class: "path", title: m[2], "data-copy": m[2] }, m[2].split("/").pop()));
    at = m.index + m[0].length;
  }
  out.push(...newsIds(text.slice(at), repo));
  return out;
}

function newsIds(text, repo) {
  const out = [];
  let at = 0;
  for (const m of text.matchAll(NEWS.task)) {
    const id = m[0], known = rows.some((r) => r.kind === "task" && r.repo === repo && r.id === id);
    out.push(text.slice(at, m.index), known ? h("a", { class: "id", href: hashOf(repo, id, "worker") }, id) : h("span", { class: "id" }, id));
    at = m.index + id.length;
  }
  out.push(text.slice(at));
  return out.filter((x) => x !== "");
}

function newsRow(e, key, repo, tagEl) {
  const read = newsLine(e.line), from = e.repo || repo;
  if (read.kind === "quote") return quoteRow(e, read, key, from, tagEl);
  const more = e.more.length ? h("div", { class: e.more.some((l) => NEWS.diff.test(l)) ? "nmore diff" : "nmore" }, e.more.join("\n")) : "";
  return h("div", { class: `nl k-${read.kind || "plain"}`, "data-copy": e.raw.join("\n") },
    h("span", { class: "mk" }, mark(NEWS_MARKS[read.kind] || "done")),
    h("div", { class: "nb" }, tagEl, h("span", { class: "words" }, newsInline(read.words, from)),
      read.details.length ? h("div", { class: "dt" }, read.details.map((d) => h("span", {}, newsInline(d, from)))) : "", more));
}

function quoteRow(e, read, key, repo, tagEl) {
  const note = e.more.length && NEWS.quoteNote.test(e.more[e.more.length - 1]) ? e.more[e.more.length - 1] : "";
  const said = [read.said, ...(note ? e.more.slice(0, -1) : e.more)].join("\n"), open = newsOpen.has(key);
  return h("div", { class: `nl quote${open ? " open" : newsLong.has(key) ? " long" : ""}`, "data-copy": e.raw.join("\n"), "data-quote": key },
    h("span", { class: "mk" }, mark("c-idle")),
    h("div", { class: "nb" }, tagEl, h("span", { class: "who" }, `${read.who} to the chief`),
      h("div", { class: "said" }, newsInline(said, repo)),
      h("button", { class: "more", type: "button", "aria-expanded": String(open), "data-copy": "" }, open ? "less" : "more"),
      note ? h("div", { class: "dt" }, h("span", {}, newsInline(note.slice(1, -1), repo))) : ""));
}

function newsItem(item, sel) {
  const shape = newsShape(item.text || ""), repo = isChief(sel) ? "" : sel.repo;
  const repos = [...new Set(shape.entries.map((e) => e.repo).filter(Boolean))];
  const from = () => h("span", { class: "from", "data-copy": "" }, "bullpen");
  const tag = (e) => (shape.head.n > 1 && e.repo ? h("span", { class: "repo", "data-copy": `${e.repo}: ` }, e.repo) : "");
  if (!shape.head) return h("div", { class: "news" }, newsRow(shape.entries[0], `${item.id}/0`, repo, from()));
  const rowsEl = shape.entries.map((e, i) => newsRow(e, `${item.id}/${i}`, repo, tag(e)));
  const words = shape.head.n === 1 && repos.length === 1 ? `news from ${repos[0]} since ${shape.head.since}` : shape.head.raw.replace(/:$/, "");
  return h("div", { class: "news digest" }, h("div", { class: "nh", "data-copy": shape.head.raw }, from(), h("span", {}, words)), rowsEl);
}

function fitQuotes(col) {
  for (const q of col.querySelectorAll(".news .quote:not(.open) .said")) quoteSize.observe(q);
}
const quoteSize = new ResizeObserver((all) => {
  const toEnds = [...new Set(all.map((e) => laneOf(e.target)))].map(keepEnd);
  for (const { target } of all) {
    if (!target.isConnected) quoteSize.unobserve(target);
    else if (target.getClientRects().length) markLong(target.closest(".quote"), target.scrollHeight > target.clientHeight + 1);
  }
  toEnds.forEach((toEnd) => toEnd());
});
function markLong(row, long) {
  row.classList.toggle("long", long);
  if (long) newsLong.add(row.dataset.quote);
  else newsLong.delete(row.dataset.quote);
}

document.addEventListener("click", (e) => {
  const more = e.target.closest(".news .quote .more");
  if (!more) return;
  const row = more.closest(".quote"), key = row.dataset.quote;
  if (newsOpen.has(key)) newsOpen.delete(key);
  else newsOpen.add(key);
  const open = newsOpen.has(key);
  row.classList.toggle("open", open);
  more.setAttribute("aria-expanded", String(open));
  more.textContent = open ? "less" : "more";
  if (!open) quoteSize.observe(row.querySelector(".said"));
});

function copiedText(range) {
  const at = range.commonAncestorContainer, inside = (at.nodeType === Node.ELEMENT_NODE ? at : at.parentElement).closest(".news .path, .news code");
  if (inside) return inside.dataset.copy;
  const frag = range.cloneContents();
  for (const el of frag.querySelectorAll("[data-copy]")) {
    const lines = el.dataset.copy.split("\n");
    el.replaceChildren(...lines.flatMap((l, i) => (i ? [h("br"), l] : [l])));
  }
  const box = h("div", { class: "copying" });
  box.append(frag);
  document.body.append(box);
  const text = box.innerText;
  box.remove();
  return text;
}

document.addEventListener("copy", (e) => {
  const s = getSelection();
  if (!s.rangeCount || s.isCollapsed) return;
  const range = s.getRangeAt(0);
  if (![...document.querySelectorAll(".news")].some((n) => range.intersectsNode(n))) return;
  e.clipboardData.setData("text/plain", copiedText(range));
  e.preventDefault();
});
