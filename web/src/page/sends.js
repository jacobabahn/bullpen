// What's sent from here: a message (tell, or a coordinator's say) or a reply to a
// coordinator's question. Each shows at once, as a bubble, and is posted in its turn: one at
// a time for an agent, as the server takes them, in the order they were sent. Then its
// chat's own item takes its place. One refused, or whose answer never came, stays with why,
// Retry and Edit, and nothing here sends it again by itself; those waiting behind it stay
// too. Each POST has the send's ID, which the server runs once (sends.rs): Retry of one whose
// answer never came keeps it, so it can't be typed twice; of one refused, it has a
// new one. composer.js and cards.js have the fields they're typed in.
"use strict";

const ANSWER = 60 * 1000; // a send not answered in this long: it isn't known whether it was sent
const NO_ITEM = 5 * 60 * 1000; // one sent whose chat never has it (a slash command) goes after this
const WAITED = 60 * 60 * 1000; // and one a coordinator's input waits with, after this
const TAKEN_IN = 3000; // how long a queued item that went may take to come back as a message
const FLUSHED = 5000; // and one that waited, once a later one's item says the input was emptied (the watcher looks every 3 s)
const ONCE = "Retry sends it only if it wasn't.";
const LOST = `The server's answer didn't come, so it isn't known whether this was sent. ${ONCE}`;
const BEHIND = "Not sent: the one before it wasn't, or may not have been.";
/** One waiting behind what wasn't sent: not sent either, but one posted before may have been. */
const unsent = (s) => (s.again ? { state: "unknown", why: LOST } : { state: "refused", why: BEHIND });
const APART = 5000; // how much earlier than it's sent, by the server's clock, an item may say it is

// Each: {n, at, kind: "tell" or "reply", agent ("repo/id"), from (the chat it's sent from), to
// (the chat its item comes in), ask (the question a reply answers), raw (as typed), text (as
// sent), now (not to wait in its queue), uid (its ID), again (it's posted again with it), maybe (the
// server says it may have been typed: Retry types it again), state, why, said, turn, end, before, item, over}. `state`: waiting (for its turn), going, taken,
// refused or unknown. `before`: the items with its words its chat had already, or null when
// that isn't known. `item`: its chat's own, {id, kind, line} (-1: all of it). `end`: when one sent, with none, goes.
// `over`: the turn that took it in was heard to end, or it isn't known any more whether its
// agent works (working.js).
let sends = [];
let sendNo = 0;

const sentAs = (raw) => raw.replace(/\s*\n\s*/g, " ").trim(); // one line: a line break is a space
const squash = (text) => text.replace(/\s+/g, " ").trim();
const OWN = new Set(["you", "queued", "coordinator"]); // the kinds of item a message can be
const failed = (s) => s.state === "refused" || s.state === "unknown";
/** Is it done with: taken, and its chat has it, not only as one that waits there? */
const landed = (s) => s.state === "taken" && !!s.item && s.item.kind !== "queued";

/** Send these words from what's shown (now: to be taken in at once, steer.js). Whether there was anything to send. */
function sendFrom(sel, kind, raw, ask, now = false) {
  const text = sentAs(raw);
  if (!text) return false;
  const agent = keyOfTask(sel);
  put({ n: ++sendNo, kind, agent, id: sel.id, url: actUrl(sel, kind), from: keyOf(sel), to: `${agent}/worker`, ask, raw, text, now });
  return true;
}

/** At the end of what's sent, to go in its turn; `again`: as the same send, which may have its item. */
function put(s, again = false) {
  if (!again) Object.assign(s, { at: Date.now(), uid: newId(), before: hadAlready(s) });
  Object.assign(s, { again, maybe: false, state: "waiting", why: "", said: "", item: null, end: 0, over: false });
  sends.push(s);
  next(s.agent);
  drawSends(true, s);
}

/** The IDs of the items with its words that are there before it's sent; null when its chat
 * isn't one shown, or isn't read yet. */
function hadAlready(s) {
  const L = laneReading(s.to);
  return L ? new Set(itemsLike(L.chat, s).map((i) => i.id)) : null;
}
const itemsLike = (chat, s) => chat.items.filter((i) => placesIn(i, s.text).length);
function placesIn(item, text) {
  if (!OWN.has(item.kind)) return [];
  if (isOf(item, text)) return [-1];
  const lines = (item.text || "").split("\n").map(squash);
  return lines.length < 2 ? [] : lines.flatMap((l, n) => (l === squash(text) ? [n] : []));
}
/** Are these its words? Where a paste starts or ends their spaces aren't kept, and what was
 * typed around it may be in the item too. */
function isOf(item, text) {
  if (textOf(item) === squash(text)) return true;
  const bare = (t) => t.replace(/\s+/g, ""), want = bare(text);
  const pastes = (item.parts || []).filter((p) => p.pasted != null);
  return pastes.length > 0 && (bare(textOf(item)) === want || pastes.some((p) => bare(p.pasted) === want));
}

/** Post the agent's next, once none of its is going. */
async function next(agent) {
  const its = sends.filter((s) => s.agent === agent);
  const s = its.find((x) => x.state === "waiting");
  if (!s || its.some((x) => x.state === "going") || steering(agent)) return;
  s.state = "going";
  const turn = (s.turn = (s.turn || 0) + 1);
  const late = setTimeout(() => answered(s, turn, { lost: true }), ANSWER);
  const out = await post(s.url, { text: s.text, send: s.uid, ...(s.now ? { now: true, others: queuedHere(agent) } : {}) });
  clearTimeout(late);
  answered(s, turn, out);
}

/** A send was answered; one whose answer came after all is put right. */
function answered(s, turn, out) {
  if (s.turn !== turn || !sends.includes(s) || !["going", "unknown"].includes(s.state)) return;
  const lost = out.lost || (s.again && out.bare); // a 403, say: the first may have been sent all the same
  if (out.ok || ((lost || out.unknown) && s.item)) taken(s, out.said || "");
  else if (s.state === "unknown" && lost) return;
  else if (lost) notSent(s, "unknown", LOST);
  else if (out.unknown) {
    s.maybe = true;
    notSent(s, "unknown", `It may have been sent all the same: ${(out.error || "").replace(/\.$/, "")}. Look in its pane first: Retry sends it again.`);
  }
  else {
    Object.assign(s, { item: null, over: false }); // an item that looked like it wasn't
    const why = out.error || "it wasn't sent";
    notSent(s, "refused", /nothing was sent/.test(why) ? `${upper(why)}.` : `Not sent: ${why.replace(/\.$/, "")}.`);
  }
  next(s.agent);
}

function taken(s, said) {
  Object.assign(s, { state: "taken", said, why: "" });
  if (s.kind === "tell") endIn(s, waits(s) ? WAITED : NO_ITEM);
  if (s.kind === "tell" && !waits(s)) workSoon(s);
  const words = said ? `${upper(said)}.` : "Sent.";
  hear(words);
  for (const L of lanesOn()) {
    if (L.sel.view !== "term" || !shows(s, keyOf(L.sel))) continue; // the chat's bubble isn't seen there
    L.hint = { text: words };
    drawHint(L);
  }
  drawSends(false);
}

/** It goes in this long, or sooner if that's said already, unless its item comes. */
function endIn(s, ms) {
  const at = Date.now() + ms;
  if (s.end && s.end <= at) return;
  s.end = at;
  setTimeout(() => sends.includes(s) && !s.item && drawSends(false), ms + 50);
}
const ended = (s) => s.state === "taken" && !s.item && !!s.end && Date.now() > s.end;

/** It wasn't sent, or that isn't known: it stays, and so do those waiting behind it, for the
 * person to send again in the order they choose. */
function notSent(s, state, why) {
  Object.assign(s, { state, why });
  const behind = sends.filter((x) => x.agent === s.agent && x.state === "waiting");
  for (const x of behind) Object.assign(x, unsent(x));
  const more = behind.length ? ` ${behind.length === 1 ? "The one" : `The ${behind.length}`} behind it ${behind.length === 1 ? "wasn't" : "weren't"} sent either.` : "";
  if (lanesOn().some((L) => shows(s, keyOf(L.sel)))) hear(why + more);
  else toast(`${s.id}: ${why}${more}`, true); // it's in its own chat; here it's only said
  drawSends(false);
}

/** Say it to a screen reader, where it's seen already. */
const hearEl = h("div", { class: "hear", id: "heard-send", role: "status", "aria-live": "polite" });
document.body.append(hearEl);
function hear(text) {
  hearEl.replaceChildren(h("span", {}, text)); // a new element: the same words twice are said twice
}

const shows = (s, key) => s.from === key || s.to === key;

// ----- its chat's own item -----
/** Give each send of the lane's chat its own item, and forget those done with. An item is the
 * oldest's of those known to be sent, or being sent, before it's one's of which it isn't known. */
function settle(L) {
  const chat = L.chat;
  if (!chat || chat.state !== "ok") return;
  const mine = sends.filter((s) => s.to === chat.key && s.kind === "tell");
  const has = new Set(chat.items.map((i) => i.id));
  for (const s of mine) {
    if (!s.item || s.item.kind !== "queued" || has.has(s.item.id)) continue;
    s.item = null;
    s.said = ""; // what it said of its queue is over
    endIn(s, TAKEN_IN);
  }
  for (const s of mine) if (["going", "taken"].includes(s.state)) claim(chat, s, mine);
  for (const s of mine) if (s.state === "unknown" && claim(chat, s, mine)) Object.assign(s, { state: "taken", why: "" }); // known now
  mine.forEach((s, i) => { // its item isn't coming, with a later one's there
    if (s.state === "taken" && !s.item && mine.slice(i + 1).some(landed)) waits(s) ? endIn(s, FLUSHED) : (s.end = 1);
  });
  const over = new Set(mine.filter(ended));
  if (mine.every((s) => landed(s) || over.has(s))) mine.forEach((s) => over.add(s)); // until then an item is known as its send's
  sends = sends.filter((s) => !over.has(s));
}

/** Its item (or its line of one), if it's there and no other send's. Whether it has one. */
function claim(chat, s, mine) {
  if (s.item) return true;
  const others = mine.filter((x) => x.item).map((x) => x.item);
  const free = (i, line) => !others.some((o) => o.id === i.id && (o.line === line || o.line < 0 || line < 0));
  const fresh = (i) => (s.before ? !s.before.has(i.id) : !(stamp(i.at) < s.at - (ahead ?? 0) - APART));
  for (const i of chat.items.filter(fresh)) {
    const line = placesIn(i, s.text).find((n) => free(i, n));
    if (line === undefined) continue;
    s.item = { id: i.id, kind: i.kind, line };
    return true;
  }
  return false;
}

/** More items from before came, to this chat: none of them is what was sent since. */
function earlierCame(chat, items) {
  for (const s of sends) if (s.before && s.to === chat.key) for (const i of items) s.before.add(i.id);
}

// ----- drawing -----
/** Was it taken in to be typed later (a coordinator's input has something half-typed)? */
const waits = (s) => s.state === "taken" && !!s.said && !/^(sent|typed) /.test(s.said);

/** A send's bubble, in a lane's chat (or Mission's inbox): a quiet word while it's on its
 * way, why and what to do when it wasn't. */
function sendEl(s, L) {
  const away = ["waiting", "going"].includes(s.state) || waits(s);
  const other = s.from !== s.to && s.kind === "tell" && s.state === "taken";
  const words = s.state === "waiting" ? "Waiting: it goes after the one before it" : s.state === "going" ? "On its way…"
    : waits(s) ? `${upper(s.said)}.` : failed(s) ? s.why : other ? "Sent to its worker" : s.kind === "reply" ? "Sent" : clock(s.at);
  return h("div", { class: `msg me ${away ? "queued" : failed(s) ? "unsent" : ""}`, "data-send": s.n, tabindex: "-1" }, h("div", {},
    h("div", { class: "bubble" }, s.text),
    h("div", { class: "meta num" }, words),
    failed(s) ? h("div", { class: "unsent-b" },
      h("button", { class: "btn", type: "button", "data-again": "retry" }, "Retry"),
      h("button", { class: "btn", type: "button", "data-again": "edit", disabled: s.kind === "reply" ? !replyLine(s) : !L || offFor(L.sel) }, "Edit")) : ""));
}

/** Is it a reply to the question its task asks now; and is that question's card in the lane's chat? */
const asked = (s, r) => s.kind === "reply" && asksFor(r) && (r.task.why || "") === s.ask;
const cardsOn = (L) => !!L.chat && L.chat.state === "ok" && !!L.sel && L.sel.view === "chat";
const onCard = (L, s, r) => asked(s, r) && cardsOn(L);
/** Is there a line its words can go back to: its card's in a chat shown, or its row's on Mission? */
function replyLine(s) {
  const r = rows.find((x) => x.kind === "task" && keyOfTask(x) === s.agent);
  return asksFor(r) && (onMission() || lanesOn().some((L) => cardsOn(L) && rowFor(L.sel) === r));
}

/** The bubbles of a lane's sends, but for those its items show and a card's replies. */
function sendEls(L) {
  const r = rowFor(L.sel), key = keyOf(L.sel);
  settle(L);
  const known = !!fleet && !fleet.error; // else whether its card went isn't known
  sends = sends.filter((s) => !ended(s) && !(known && s.kind === "reply" && s.state === "taken" && shows(s, key) && !asked(s, r))); // its card went
  return sends.filter((s) => shows(s, key) && !s.item && !onCard(L, s, r)).map((s) => sendEl(s, L));
}
/** A card's replies. */
const replyEls = (L, r) => sends.filter((s) => s.agent === keyOfTask(L.sel) && onCard(L, s, r)).map((s) => sendEl(s, L));

/** In >_, over the box: what's queued (its Send now), and those not sent yet, or that weren't
 * (the pane shows the rest). */
function overBox(L) {
  const key = keyOf(L.sel);
  settle(L);
  const queued = L.chat && L.chat.key === key ? queuedNow(L).map((i) => queuedEl(i, L)) : [];
  return [...queued, ...sends.filter((s) => shows(s, key) && !s.item && !ended(s) && (s.state !== "taken" || waits(s))).map((s) => sendEl(s, L))];
}

/** The bubbles again, where they are: in each chat shown (or only in those that show `s`), and
 * on Mission. */
function drawSends(toEnd, s) {
  drawUpdate(); // what Reload says of them
  drawMission();
  for (const L of lanesOn()) if (!s || shows(s, keyOf(L.sel))) drawSendsIn(L, toEnd);
}
/** A lane's bubbles again: its chat's column, or over the box in >_. */
function drawSendsIn(L, toEnd) {
  drawUpdate();
  drawItems(L, toEnd);
  const at = my(L, "sends");
  if (!at) return;
  const toLast = keepEnd(L), refocus = keepFocus(at);
  at.replaceChildren(...overBox(L));
  refocus();
  at.scrollTop = at.scrollHeight;
  toLast();
}

// ----- Retry and Edit -----
function sendAgain(n, what, L) {
  const s = sends.find((x) => x.n === n);
  if (!s || !failed(s)) return;
  if (what === "retry") {
    sends = sends.filter((x) => x !== s);
    if (s.kind === "tell") L.suggest.away = true; // as any message does
    drawSuggest(L);
    return put(s, s.state === "unknown" && !s.maybe && !!s.uid); // the last sent now
  }
  if (!wordsBack(s, L)) return;
  sends = sends.filter((x) => x !== s);
  drawSends(false);
}

/** Its words into the field they were typed in (a reply's line, or the lane's box), before what's typed there since. */
function wordsBack(s, L) {
  const el = s.kind === "reply" ? document.querySelector(`[data-reply="${CSS.escape(s.agent)}"] input`) : my(L, "say");
  if (!el || el.disabled) return false;
  const raw = s.raw.trim(), sep = s.kind === "reply" ? " " : "\n";
  el.value = el.value.trim() ? raw + sep + el.value : raw;
  el.dispatchEvent(new Event("input", { bubbles: true }));
  el.focus();
  el.setSelectionRange(raw.length, raw.length);
  return true;
}

document.addEventListener("click", (e) => {
  const b = e.target.closest("[data-again]");
  if (b && !b.disabled) sendAgain(Number(b.closest("[data-send]").dataset.send), b.dataset.again, laneOf(b));
});
