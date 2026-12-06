// The event streams (/events), one for each chat shown (lanes.js): the snapshot, and each
// chat, kept up to date.
"use strict";

let hiddenAt = 0; // when the page was hidden (the phone slept, another tab)
const QUIET = 40 * 1000; // a stream quiet for this long is dead, whatever the browser says
const ASLEEP = 5 * 1000; // hidden for this long, the phone may have cut it without saying

/** What a lane's stream is for: its chat, its screen, on Status the panels, with no chief's lane its asks and log. */
function aimFor(L) {
  const sel = L.sel, q = [];
  if (isChief(sel)) q.push("watch=chief");
  else if (sel) q.push(`watch=${enc(sel.repo)}/${enc(sel.id)}${isCoordId(sel.id) ? "" : "/" + sel.who}`);
  else if (L === lanes.main && !lanes.chief.sel && (onMission() || onStatus())) q.push("chief=1");
  if (sel && sel.view === "term") q.push("screen=1");
  if (L === lead() && onStatus() && panelQuery()) q.push(`panels=${panelQuery()}`);
  return q.join("&");
}

/** Open the lane's event stream, from where its last one got to (`last`, and the chat's
 * `cursor`): the server sends what was missed, or a fresh snapshot and the chat whole when
 * that's too old. One that drops reconnects by itself, from its own last event; one the
 * server refused (a 502 while bullpen web restarts) is opened again here. Only the lead
 * lane's hears what's for the whole page. */
function watch(L, dropped = false) {
  if (L.stream) L.stream.close();
  clearTimeout(L.retry);
  if (dropped) noWorking(L);
  L.heardAt = Date.now();
  const sel = L.sel, key = keyOf(sel), chat = L.chat, q = [];
  L.aim = aimFor(L);
  L.watched = key;
  if (L.aim) q.push(L.aim);
  if (sel && chat && chat.key === key && chat.state === "ok" && chat.cursor != null) {
    q.push(`cursor=${chat.cursor}`);
    if (chat.transcript) q.push(`transcript=${enc(chat.transcript)}`);
    if (chat.source) q.push(`source=${enc(chat.source)}`);
  }
  if (L.lastId) q.push(`last=${enc(L.lastId)}`);
  const mine = new EventSource("/events" + (q.length ? "?" + q.join("&") : ""));
  L.stream = mine;
  const leads = () => lead() === L, chiefs = isChief(sel) || L.aim.split("&").includes("chief=1");
  const heard = (on) => {
    if (!leads()) return;
    live = on;
    drawSide();
    drawUpdate();
  };
  mine.onopen = () => {
    L.heardAt = Date.now();
    heard(true);
    const unread = dropped && L.chat && L.chat.key === key && L.chat.state === "error";
    dropped = false;
    if (unread) openChat(L, true);
  };
  mine.onerror = () => {
    dropped = true;
    noWorking(L);
    heard(false);
    if (mine.readyState === EventSource.CLOSED && L.stream === mine) L.retry = setTimeout(() => watch(L, true), 3000);
  };
  /** Hear an event: of the chat the lane shows only (the stream of the chat before stays
   * open while a chat is read), unless it's for the whole page or the chief's. */
  const on = (name, any, hear) => mine.addEventListener(name, (e) => {
    L.heardAt = Date.now();
    heardId(L, e.lastEventId);
    if (any === "chief" ? chiefs : any ? leads() : !!L.sel && key === keyOf(L.sel)) hear(e);
  });
  on("ping", true, () => {});
  on("fleet", true, (e) => {
    live = true;
    try { setFleet(JSON.parse(e.data)); } catch (err) { /* a bad snapshot: keep the last */ }
  });
  on("page", true, heardPage);
  on("done", true, heardDone);
  on("mission", true, heardMission);
  on("asks", "chief", heardAsks);
  on("chief-log", "chief", heardLog);
  on("prompt", false, (e) => heardPrompt(L, e));
  on("suggestion", false, (e) => heardSuggestion(L, e));
  on("working", false, (e) => heardWorking(L, e));
  on("screen", false, (e) => heardScreen(L, key, e.data));
  on("chat", false, (e) => {
    const chat = L.chat;
    if (!chat || chat.key !== key || chat.state === "loading") return; // the stream opened once it's read sends this again
    let data;
    try { data = JSON.parse(e.data); } catch (err) { return; }
    // the chat drawn again from the start (it moved to another transcript): as /api/chat has it
    if (data.reset) {
      clearTimeout(L.reread);
      Object.assign(chat, { state: "ok", lost: false, items: [], more: !!data.more, source: data.source, why: data.why, agent: data.agent });
    }
    if (chat.state !== "ok") return;
    if (data.cursor != null) Object.assign(chat, { cursor: data.cursor, transcript: data.transcript });
    merge(chat, data.items || []);
    drawMission();
    drawSendsIn(L, false);
  });
}

/** An event's id: its first part is the server's run. Another than before has forgotten
 * the actions the earlier one took, so none of them will end here; one it took itself,
 * before this stream was open, will. */
function heardId(L, id) {
  if (!id) return;
  const run = id.split(".")[0];
  if (run !== L.lastId.split(".")[0]) {
    const forgotten = [...act.running].filter(([, r]) => r.id && r.id.split(".")[0] !== run);
    for (const [k] of forgotten) act.running.delete(k);
    if (forgotten.length) {
      drawSide();
      drawHead();
    }
  }
  L.lastId = id;
}

/** Read the lane's chat, then open its stream from where it was read to, so nothing falls
 * between the two. One the server didn't answer for is read again in 3 seconds (what's
 * shown stays meanwhile), or when a stream that dropped is back. */
async function openChat(L, again = false) {
  const key = keyOf(L.sel);
  clearTimeout(L.reread);
  if (!(await readChat(L, again))) return;
  const c = L.chat;
  if (!L.sel || keyOf(L.sel) !== key) return;
  if (c.state === "ok" || L.watched !== key) watch(L);
  if (c.lost) L.reread = setTimeout(() => L.chat === c && c.state === "error" && openChat(L, true), 3000);
}

/** The lanes with a stream open. */
const streaming = () => [lanes.main, lanes.chief].filter((L) => L.stream);

/** Open a stream again if it has been quiet too long to be open. */
function awake() {
  if (document.hidden) return;
  for (const L of streaming()) if (Date.now() - L.heardAt > QUIET) watch(L, true);
}

/** The page is seen again: a stream that dropped is opened at once, not when the browser
 * gets to it, and so is one the phone may have cut while the page was hidden. */
function seen() {
  if (document.hidden) return void (hiddenAt = Date.now());
  const slept = hiddenAt && Date.now() - hiddenAt > ASLEEP;
  hiddenAt = 0;
  for (const L of streaming()) if (slept || L.stream.readyState !== EventSource.OPEN) watch(L, true);
}

/** Every stream opened again: the browser's were closed (back from where it kept the page, or online again). */
const watchAgain = () => streaming().forEach((L) => watch(L, true));

function setFleet(f) {
  const first = !fleet || !!fleet.error;
  fleet = f;
  rows = rowsOf(f);
  sections = sectionsOf(f, rows);
  if (!f.error) openWanting();
  const revealed = revealShown();
  drawSide();
  if (revealed) showRow();
  drawHead();
  chiefFleet();
  actFleet();
  picked();
  if (first) drawSends(false); // a reply from before a load: whether its card went is known now
  drawUpdate();
  if (pal.on) drawPalette();
}

async function readFleet() {
  const from = Date.now();
  try {
    const res = await fetch("/api/fleet", { headers: { Accept: "application/json" } });
    noteClock(res, from);
    if (res.ok && !fleet) setFleet(await res.json());
  } catch (e) { /* the stream brings it */ }
}
