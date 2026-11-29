// The chat the hash names: its header, its items, and reading them (/api/chat).
"use strict";

// ---------- the chat: header ----------
function header(sel, r) {
  const isTask = !r || r.kind === "task";
  const t = (r && r.task) || {};
  const st = r ? r.status : "";
  const hasReview = isTask && t.review && typeof t.review === "object";
  const who = hasReview ? sel.who : "worker";
  const role = !isTask ? "Coordinator" : who === "reviewer" ? "Reviewer" : "Worker";
  const model = who === "reviewer" ? hasReview && t.review.model : t.worker_model || t.model;
  const l3 = [h("span", { class: `status ${statusClass(st)}` }, r ? (isTask ? STATUS[st] || st : COORD[st]) : "Not running now")];
  if (st === "ready" || st === "finished") {
    if (typeof t.pr === "string" && t.pr) l3.push(prLink(t.pr));
    else if (t.local) l3.push(h("span", { class: "wh" }, "Local branch"));
    if (t.diffstat) l3.push(h("span", { class: "wh num" }, t.diffstat));
  }
  if (hasReview) {
    l3.push(h("span", { class: "seg", role: "group", "aria-label": "Whose chat" },
      ["worker", "reviewer"].map((w) => h("a", { href: hashOf(sel.repo, sel.id, w, sel.view), "aria-current": w === who ? "page" : false }, upper(w)))));
  }
  const term = sel.view === "term";
  l3.push(h("span", { class: "seg view", role: "group", "aria-label": "View" },
    h("a", { href: hashOf(sel.repo, sel.id, who), "aria-current": term ? false : "page" }, "Chat"),
    h("a", { href: hashOf(sel.repo, sel.id, who, "term"), "aria-current": term ? "page" : false, title: "The pane's screen", "aria-label": "The pane's screen" },
      h("span", { class: "mono" }, ">_"))));
  return h("header", { class: "head" },
    h("a", { class: "back", href: "#", "aria-label": "All coordinators and tasks" }, svg(ICON.back)),
    h("div", { class: "head-main" },
      h("div", { class: "head-l1" }, mark(r ? markFor(r) : "done"), h("span", { class: "id" }, sel.id), h("span", {}, sel.repo),
        h("span", { class: "chip quiet" }, role + (model ? ` · ${upper(model)}` : ""))),
      h("h1", { class: "head-title" }, r ? r.title : sel.id),
      h("div", { class: "head-l3" }, l3)),
    h("div", { class: "actions" }, actions(r, sel)));
}

/** A task's pull request (its `pr` is the URL) as a link: "Pull request #16", as the
 * board's pr_short reads the number. */
function prLink(url) {
  const n = (url.match(/\/pull\/(\d+)/) || [])[1];
  const safe = /^https?:\/\//.test(url);
  return h(safe ? "a" : "span", { class: "wh", href: safe ? url : false, target: safe ? "_blank" : false, rel: safe ? "noreferrer" : false },
    n ? `Pull request #${n}` : "Pull request");
}

function statusClass(st) {
  return { needs: "needs", blocked: "needs", stopped: "stopped", ready: "ready", finished: "ready", review: "review" }[st] || "";
}

// ---------- the chat: items ----------
function parts(item) {
  const ps = item.parts || [{ text: item.text || "" }];
  return ps.map((p) => p.pasted != null
    ? h("div", { class: "paste" }, h("span", { class: "ic" }, "TXT"),
      h("span", {}, h("b", {}, `Pasted text, ${p.lines} ${p.lines === 1 ? "line" : "lines"}`), (p.pasted.split("\n")[0] || "").slice(0, 200)))
    : h("span", {}, p.text));
}

function newsItem(item, sel) {
  const [first, ...rest] = (item.text || "").split("\n");
  const target = item.task && rows.find((r) => r.kind === "task" && r.repo === sel.repo && r.id === item.task);
  return h("div", { class: "news" },
    h("span", { class: "mk" }, mark(target ? target.mark : "done")),
    h("span", {}, h("span", { class: "from" }, "bullpen"),
      target ? h("a", { href: hashOf(sel.repo, item.task, "worker") }, first) : first,
      rest.length ? h("pre", {}, rest.join("\n")) : ""));
}

function toolsItem(item) {
  const open = opened.has(item.id);
  const head = item.doing
    ? [mark("working"), h("span", { class: "run" }, item.doing)]
    : [svg(ICON.chev), h("span", {}, item.summary || "Used tools")];
  return h("div", { class: open ? "tools msg open" : "tools msg", "data-tools": item.id },
    h("button", { type: "button", "aria-expanded": String(open) }, head, item.ms >= 1000 ? h("span", { class: "dur" }, span(item.ms)) : ""),
    h("div", { class: "calls" }, (item.calls || []).map(callLine)));
}

const WORDS = new Set(["Agent", "Task", "WebSearch", "Skill", "ToolSearch"]);
/** Is what a call did in words (an agent's task, Bash's description), not code? A Bash
 * call with a description says it as it is while it runs (items.rs, doing). */
const words = (c) => WORDS.has(c.name) || (c.name === "Bash" && !!c.what && c.doing === c.what);
function callLine(c) {
  const st = c.state === "done" ? h("span", { class: "st ok", title: "Done" }, "✓")
    : c.state === "failed" ? h("span", { class: "st bad" }, "failed")
    : h("span", { class: "st", title: "Running" }, "…");
  return h("div", { class: "call" },
    h("div", { class: "top" }, h("span", { class: "tn", title: c.name }, c.name),
      h("span", { class: words(c) ? "lab words" : "lab", title: c.what || false }, c.what || c.doing || ""), st),
    c.error ? h("div", { class: "out err" }, c.error) : "",
    c.tail ? h("div", { class: "out" }, c.tail) : "");
}

function saidItem(item) {
  const el = h("div", { class: "msg say" });
  if (typeof item.html === "string") {
    el.innerHTML = item.html; // escaped by the server's markdown.rs
  } else {
    for (const p of (item.text || "").split(/\n{2,}/)) el.append(h("p", { class: "plain" }, p));
  }
  return el;
}

function itemEl(item, sel) {
  switch (item.kind) {
    case "brief":
      return h("div", { class: "brief" }, svg(ICON.doc),
        h("span", {}, item.file ? "Started from its brief" : "Started by bullpen"),
        item.file ? h("span", { class: "file" }, item.file) : "", h("span", { class: "num" }, clock(item.at)));
    case "you":
      return h("div", { class: "msg me" }, h("div", {}, h("div", { class: "bubble" }, parts(item)), h("div", { class: "meta num" }, clock(item.at))));
    case "coordinator": {
      const r = rows.find((x) => x.kind === "task" && x.repo === sel.repo && x.id === sel.id);
      const from = r && r.coordinator ? `${r.coordinator}, the coordinator` : "The coordinator";
      return h("div", { class: "msg me coord" }, h("div", {},
        h("div", { class: "bubble" }, h("span", { class: "who" }, from), parts(item)), h("div", { class: "meta num" }, clock(item.at))));
    }
    case "queued":
      return h("div", { class: "msg me queued" }, h("div", {}, h("div", { class: "bubble" }, item.text), h("div", { class: "meta" }, "Waiting for its turn")));
    case "news": return newsItem(item, sel);
    case "said": return saidItem(item);
    case "tools": return toolsItem(item);
    case "question": return questionItem(item, sel);
    case "worked": case "compacted": case "interrupted":
      return h("div", { class: "sysline" }, item.text || "");
    case "error": return h("div", { class: "errline" }, item.text || "");
    default: return null; // a kind this page doesn't know yet
  }
}

// ---------- the chat: drawing ----------
function rowFor(sel) {
  return sel && rows.find((r) => isSel(r, sel));
}

function drawMain() {
  const sel = route();
  $("app").classList.toggle("list", !sel);
  const main = $("main");
  if (!sel) {
    main.replaceChildren(h("div", { class: "scroll" }, h("div", { class: "empty" },
      h("b", {}, "Pick a coordinator or a task"), "⌘K jumps to one by its ID, title or repository; n goes to the next that needs you.")));
    return;
  }
  const isCoord = /^c\d+$/.test(sel.id);
  const head = header(sel, rowFor(sel));
  if (sel.view === "term") {
    main.replaceChildren(head, ...termView(sel, isCoord));
    return void drawScreen();
  }
  const scroll = h("div", { class: "scroll", id: "scroll" }, h("div", { class: "col", id: "col" }));
  main.replaceChildren(head, scroll, dock(sel, isCoord));
  drawItems(true);
}

/** Only the header again (the snapshot changed), keeping the chat as it is. */
function drawHead() {
  const sel = route(), old = document.querySelector(".head");
  if (sel && old) old.replaceWith(header(sel, rowFor(sel)));
}

/** The chat's items into its column; at the bottom stays at the bottom. */
function drawItems(toEnd) {
  const col = $("col"), scroll = $("scroll"), sel = route();
  if (!col || !sel) return;
  const atEnd = toEnd || scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight < 80;
  const kids = [];
  if (!chat || chat.state === "loading") {
    kids.push(h("div", { class: "empty" }, "Reading its chat…"));
  } else if (chat.state === "missing") {
    kids.push(h("div", { class: "empty" }, h("b", {}, "Chat isn't served yet"),
      "This bullpen web doesn't serve chats yet; the sidebar still updates as things change."));
  } else if (chat.state === "error") {
    kids.push(h("div", { class: "empty" }, h("b", {}, "This chat can't be read"), chat.error));
  } else {
    if (chat.more) kids.push(h("button", { class: "btn earlier", type: "button", id: "earlier" }, "Earlier"));
    if (chat.source === "none" || !chat.items.length) {
      kids.push(h("div", { class: "empty" }, h("b", {}, "No chat to show"),
        chat.source === "none" ? chat.why || "Its Claude Code transcript wasn't found: it may not have started, or it isn't Claude Code." : "Nothing has been said yet."));
    }
    chat.items.forEach((item, i) => {
      const el = itemEl(item, sel);
      if (el) kids.push(el);
      if (i === 0 && chat.source === "title") {
        kids.push(h("div", { class: "source" }, "Found by its title: bullpen hasn't recorded which conversation is its own, so this may be an earlier one."));
      }
    });
    kids.push(...actCards(sel));
  }
  const refocus = keepFocus(col);
  col.replaceChildren(...kids);
  refocus();
  if (atEnd) scroll.scrollTop = scroll.scrollHeight;
}

// ---------- the chat: reading it ----------
function chatUrl(sel, before) {
  const q = new URLSearchParams();
  if (!/^c\d+$/.test(sel.id)) q.set("who", sel.who);
  if (before) q.set("before", before);
  return `/api/chat/${encodeURIComponent(sel.repo)}/${encodeURIComponent(sel.id)}?${q}`;
}

/** Read the chat; `again`, one that couldn't be read, which stays as it is (its error
 * shown) until the answer. Whether the answer was taken: not when another chat was
 * picked, this one is being read once more, or the stream brought it meanwhile. */
async function readChat(sel, again = false) {
  const key = keyOf(sel);
  const reread = again && chat && chat.key === key && chat.state === "error";
  if (!reread) chat = { key, state: "loading", items: [] };
  const mine = chat, was = mine.state;
  const turn = (mine.turn = (mine.turn || 0) + 1);
  const late = () => chat !== mine || mine.turn !== turn || mine.state !== was;
  if (!reread) drawItems(true);
  let res, body;
  try {
    res = await fetch(chatUrl(sel), { headers: { Accept: "application/json" } });
    body = await res.json().catch(() => null);
  } catch (e) {
    if (late()) return false;
    Object.assign(chat, { state: "error", lost: true, error: "The server didn't answer. Is bullpen web still running?" });
    drawItems(true);
    return true;
  }
  if (late()) return false;
  chat.lost = false;
  if (res.status === 404 && !(body && body.error)) chat.state = "missing";
  else if (!res.ok || !body) Object.assign(chat, { state: "error", error: (body && body.error) || `It answered ${res.status}.`, lost: res.status >= 502 });
  else {
    Object.assign(chat, { state: "ok", items: [], more: !!body.more, source: body.source, why: body.why, agent: body.agent,
      cursor: body.cursor, transcript: body.transcript });
    merge(body.items || []);
  }
  drawItems(true);
  return true;
}

async function readEarlier() {
  const sel = route();
  if (!chat || chat.state !== "ok" || !chat.items.length) return;
  const key = chat.key, scroll = $("scroll"), fromEnd = scroll.scrollHeight - scroll.scrollTop;
  try {
    const res = await fetch(chatUrl(sel, chat.items[0].id), { headers: { Accept: "application/json" } });
    const body = await res.json();
    if (!res.ok || !chat || chat.key !== key) return;
    const have = new Set(chat.items.map((i) => i.id));
    chat.items = [...(body.items || []).filter((i) => !have.has(i.id) && !gone(i)), ...chat.items];
    chat.more = !!body.more;
  } catch (e) {
    return;
  }
  drawItems(false);
  scroll.scrollTop = scroll.scrollHeight - fromEnd;
}

const gone = (i) => i.kind === "queued" && i.gone;

/** Items new or changed, by their ID: a changed one takes its old one's place; a
 * queued one that's gone goes. */
function merge(items) {
  for (const item of items) {
    const at = chat.items.findIndex((i) => i.id === item.id);
    if (at < 0) {
      if (!gone(item)) chat.items.push(item);
    } else if (gone(item)) chat.items.splice(at, 1);
    else chat.items[at] = item;
  }
}
