// A chat: its items, drawn into its lane (lanes.js), and reading them (/api/chat); and the main
// part, which has the chat the hash names, or Mission.
"use strict";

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

const WORDS = new Set(["Agent", "Task", "WebSearch", "Skill", "ToolSearch", "invoke_subagent", "search_web", "send_message", "schedule"]);
/** Is what a call did in words (an agent's task, Bash's description), not code? A Bash
 * call (Antigravity's run_command) with a description says it as it is while it runs (items.rs, doing). */
const words = (c) => WORDS.has(c.name) || (["Bash", "run_command"].includes(c.name) && !!c.what && c.doing === c.what);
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

function itemEl(item, L) {
  const sel = L.sel;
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
    case "chief":
      return h("div", { class: "msg me coord chief-says" }, h("div", {},
        h("div", { class: "bubble" }, h("span", { class: "who" }, "The chief"), parts(item)), h("div", { class: "meta num" }, clock(item.at))));
    case "logged": return loggedItem(item);
    case "queued":
      return queuedEl(item, L);
    case "news": return newsItem(item, sel);
    case "said": return saidItem(item);
    case "tools": return toolsItem(item);
    case "question": return questionItem(item, L);
    case "worked": case "compacted": case "interrupted":
      return h("div", { class: "sysline" }, item.text || "");
    case "error": return h("div", { class: "errline" }, item.text || "");
    default: return null; // a kind this page doesn't know yet
  }
}

// ---------- the chat: drawing ----------
function rowFor(sel) {
  if (isChief(sel)) return chiefRow();
  return sel && rows.find((r) => isSel(r, sel));
}

/** The main part: Mission, the chat the address names (beside the chief's column when that's
 * on: lanes.js), or a note to pick one. The chief's column, there already, stays as it is. */
function drawMain() {
  const sel = lanes.main.sel, two = !!lanes.chief.sel;
  menuOn = false;
  $("app").classList.toggle("list", !sel && !onMission());
  const main = $("main");
  if (!sel && !onMission()) {
    main.replaceChildren(h("div", { class: "scroll" }, h("div", { class: "empty" }, showSideBtn(),
      h("b", {}, "Pick a coordinator or a task"), "⌘K jumps to one by its ID, title or repository; n goes to the next that needs you.")));
    return;
  }
  const lead = sel ? [header(sel, rowFor(sel)), h("div", { class: "lead" }, chatBody(lanes.main))] : missionLead();
  const grid = main.querySelector(".mgrid"), kept = two && grid && $("chief");
  if (kept) {
    for (const el of [...grid.children]) if (el !== kept && el.id !== "chief-grip") el.remove();
    grid.prepend(...lead);
  } else main.replaceChildren(h("div", { class: "mgrid" }, lead, two ? [chiefGrip(), chiefEl()] : []));
  const now = main.querySelector(".mgrid");
  now.classList.toggle("two", two);
  if (onMission()) now.dataset.shows = mtab.on;
  else delete now.dataset.shows;
  if (two && !kept) drawLane(lanes.chief);
  if (sel) drawLane(lanes.main);
}

/** A chat's body, under its header: its items and the box, or >_. */
function chatBody(L) {
  if (L.sel.view === "term") return termView(L);
  return [h("div", { class: "scroll", id: L.pre + "scroll" }, h("div", { class: "col", id: L.pre + "col" }), workingEl(L)), dock(L)];
}
/** What's in a chat's body, drawn: its items, at their end, or its screen. */
function drawLane(L) {
  if (L.sel.view === "term") drawScreen(L);
  else drawItems(L, true);
}

/** The chat's items into its column; at the bottom stays at the bottom. */
function drawItems(L, toEnd) {
  const col = my(L, "col"), scroll = my(L, "scroll"), sel = L.sel, chat = L.chat;
  if (!col || !sel) return;
  const atEnd = toEnd || scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight < 80;
  const kids = [];
  settle(L); // an item says whose it is
  if (!chat || chat.state === "loading") {
    kids.push(h("div", { class: "empty" }, "Reading its chat…"));
  } else if (chat.state === "missing") {
    kids.push(h("div", { class: "empty" }, h("b", {}, "Chat isn't served yet"),
      "This bullpen web doesn't serve chats yet; the sidebar still updates as things change."));
  } else if (chat.state === "error") {
    kids.push(h("div", { class: "empty" }, h("b", {}, "This chat can't be read"), chat.error));
  } else {
    if (chat.more) kids.push(h("button", { class: "btn earlier", type: "button", id: L.pre + "earlier" }, "Earlier"));
    if (chat.source === "none" || !chat.items.length) {
      kids.push(h("div", { class: "empty" }, h("b", {}, "No chat to show"),
        chat.source === "none" ? chat.why || (onAgy(L) ? "Its Antigravity transcript wasn't found: it may not have started." : "Its Claude Code transcript wasn't found: it may not have started, or it isn't Claude Code.") : "Nothing has been said yet."));
    }
    (isChief(sel) ? withLog(chat) : chat.items).forEach((item, i) => {
      const el = itemEl(item, L);
      if (el) kids.push(el);
      if (i === 0 && chat.source === "title") {
        kids.push(h("div", { class: "source" }, "Found by its title, so this may be an earlier conversation."));
      }
    });
  }
  kids.push(...sendEls(L));
  if (chat && chat.state === "ok") kids.push(...actCards(L));
  const refocus = keepFocus(col);
  col.replaceChildren(...kids);
  refocus();
  drawWorking(L);
  if (atEnd) scroll.scrollTop = scroll.scrollHeight;
}

// ---------- the chat: reading it ----------
function chatUrl(sel, before) {
  const q = new URLSearchParams();
  if (!/^c\d+$/.test(sel.id) && !isChief(sel)) q.set("who", sel.who);
  if (before) q.set("before", before);
  if (isChief(sel)) return `/api/chat/chief?${q}`;
  return `/api/chat/${encodeURIComponent(sel.repo)}/${encodeURIComponent(sel.id)}?${q}`;
}

/** Read the lane's chat; `again`, one that couldn't be read, which stays as it is (its error
 * shown) until the answer. Whether the answer was taken: not when another chat was
 * picked, this one is being read once more, or the stream brought it meanwhile. */
async function readChat(L, again = false) {
  const sel = L.sel, key = keyOf(sel);
  if (isChief(sel) && fleet && !fleet.error && !fleet.chief) {
    L.chat = { key, state: "ok", items: [], source: "none" };
    return true;
  }
  const reread = again && L.chat && L.chat.key === key && L.chat.state === "error";
  if (!reread) L.chat = { key, state: "loading", items: [] };
  const mine = L.chat, was = mine.state;
  const turn = (mine.turn = (mine.turn || 0) + 1);
  const late = () => L.chat !== mine || mine.turn !== turn || mine.state !== was;
  if (!reread) drawItems(L, true);
  let res, body;
  const from = Date.now();
  try {
    res = await fetch(chatUrl(sel), { headers: { Accept: "application/json" } });
    noteClock(res, from);
    body = await res.json().catch(() => null);
  } catch (e) {
    if (late()) return false;
    Object.assign(mine, { state: "error", lost: true, error: "The server didn't answer. Is bullpen web still running?" });
    drawItems(L, true);
    return true;
  }
  if (late()) return false;
  mine.lost = false;
  if (res.status === 404 && !(body && body.error)) mine.state = "missing";
  else if (!res.ok || !body) Object.assign(mine, { state: "error", error: (body && body.error) || `It answered ${res.status}.`, lost: res.status >= 502 });
  else {
    Object.assign(mine, { state: "ok", items: [], more: !!body.more, source: body.source, why: body.why, agent: body.agent,
      cursor: body.cursor, transcript: body.transcript });
    merge(mine, body.items || []);
  }
  drawSendsIn(L, true); // in >_ too: what's queued
  return true;
}

async function readEarlier(L) {
  const sel = L.sel, chat = L.chat;
  if (!chat || chat.state !== "ok" || !chat.items.length) return;
  const scroll = my(L, "scroll"), fromEnd = scroll.scrollHeight - scroll.scrollTop;
  try {
    const res = await fetch(chatUrl(sel, chat.items[0].id), { headers: { Accept: "application/json" } });
    const body = await res.json();
    if (!res.ok || L.chat !== chat) return;
    const have = new Set(chat.items.map((i) => i.id));
    earlierCame(chat, body.items || []);
    chat.items = [...(body.items || []).filter((i) => !have.has(i.id) && !gone(i)), ...chat.items];
    chat.more = !!body.more;
  } catch (e) {
    return;
  }
  drawItems(L, false);
  scroll.scrollTop = scroll.scrollHeight - fromEnd;
}

const gone = (i) => i.kind === "queued" && i.gone;

/** Items new or changed, by their ID: a changed one takes its old one's place; a
 * queued one that's gone goes. */
function merge(chat, items) {
  for (const item of items) {
    const at = chat.items.findIndex((i) => i.id === item.id);
    if (at < 0) {
      if (!gone(item)) chat.items.push(item);
    } else if (gone(item)) chat.items.splice(at, 1);
    else chat.items[at] = item;
  }
}
