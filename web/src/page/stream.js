// The event stream (/events): the snapshot and what's shown, kept up to date.
"use strict";

let lastId = ""; // the last event's id, on whatever stream: one opened again goes on from there
let heardAt = 0; // when the stream was last heard, or opened: the server pings it every 15 s
let watched; // the key of what the stream watches, once there's one
let reread; // the timer that reads a chat again that couldn't be
let hiddenAt = 0; // when the page was hidden (the phone slept, another tab)
const QUIET = 40 * 1000; // a stream quiet for this long is dead, whatever the browser says
const ASLEEP = 5 * 1000; // hidden for this long, the phone may have cut it without saying

/** Open the event stream for what's shown, from where the last one got to (`last`, and
 * the chat's `cursor`): the server sends what was missed, or a fresh snapshot and the
 * chat whole when that's too old. One that drops reconnects by itself, from its own last
 * event; one the server refused (a 502 while bullpen web restarts) is opened again here. */
function watch(sel, dropped = false) {
  if (stream) stream.close();
  clearTimeout(retry);
  if (dropped) noWorking();
  heardAt = Date.now();
  const key = keyOf(sel), q = [];
  watched = key;
  if (isChief(sel)) q.push("watch=chief");
  else if (sel) q.push(`watch=${enc(sel.repo)}/${enc(sel.id)}${isCoordId(sel.id) ? "" : "/" + sel.who}`);
  if (sel && sel.view === "term") q.push("screen=1");
  if (onMission() && panelQuery()) q.push(`panels=${panelQuery()}`);
  if (sel && chat && chat.key === key && chat.state === "ok" && chat.cursor != null) {
    q.push(`cursor=${chat.cursor}`);
    if (chat.transcript) q.push(`transcript=${enc(chat.transcript)}`);
    if (chat.source) q.push(`source=${enc(chat.source)}`);
  }
  if (lastId) q.push(`last=${enc(lastId)}`);
  const mine = new EventSource("/events" + (q.length ? "?" + q.join("&") : ""));
  stream = mine;
  mine.onopen = () => {
    live = true;
    heardAt = Date.now();
    drawSide();
    drawUpdate();
    const unread = dropped && chat && chat.key === key && chat.state === "error";
    dropped = false;
    if (unread) openChat(route(), true);
  };
  mine.onerror = () => {
    live = false;
    dropped = true;
    noWorking();
    drawSide();
    drawUpdate();
    if (mine.readyState === EventSource.CLOSED && stream === mine) retry = setTimeout(() => watch(route(), true), 3000);
  };
  /** Hear an event: of what's shown only (the stream of the chat before stays open while
   * a chat is read), unless it's for any page. */
  const on = (name, any, hear) => mine.addEventListener(name, (e) => {
    heardAt = Date.now();
    heardId(e.lastEventId);
    if (any || key === keyOf(route())) hear(e);
  });
  on("ping", true, () => {});
  on("fleet", true, (e) => {
    live = true;
    try { setFleet(JSON.parse(e.data)); } catch (err) { /* a bad snapshot: keep the last */ }
  });
  on("page", true, heardPage);
  on("done", true, heardDone);
  on("mission", false, heardMission);
  on("asks", false, heardAsks);
  on("chief-log", false, heardLog);
  on("prompt", false, heardPrompt);
  on("suggestion", false, heardSuggestion);
  on("working", false, heardWorking);
  on("screen", false, (e) => heardScreen(key, e.data));
  on("chat", false, (e) => {
    if (!chat || chat.key !== key || chat.state === "loading") return; // the stream opened once it's read sends this again
    let data;
    try { data = JSON.parse(e.data); } catch (err) { return; }
    // the chat drawn again from the start (it moved to another transcript): as /api/chat has it
    if (data.reset) {
      clearTimeout(reread);
      Object.assign(chat, { state: "ok", lost: false, items: [], more: !!data.more, source: data.source, why: data.why, agent: data.agent });
    }
    if (chat.state !== "ok") return;
    if (data.cursor != null) Object.assign(chat, { cursor: data.cursor, transcript: data.transcript });
    merge(data.items || []);
    drawSends(false);
  });
}

/** An event's id: its first part is the server's run. Another than before has forgotten
 * the actions the earlier one took, so none of them will end here; one it took itself,
 * before this stream was open, will. */
function heardId(id) {
  if (!id) return;
  const run = id.split(".")[0];
  if (run !== lastId.split(".")[0]) {
    const forgotten = [...act.running].filter(([, r]) => r.id && r.id.split(".")[0] !== run);
    for (const [k] of forgotten) act.running.delete(k);
    if (forgotten.length) {
      drawSide();
      drawHead();
    }
  }
  lastId = id;
}

/** Read the chat, then open its stream from where it was read to, so nothing falls
 * between the two. One the server didn't answer for is read again in 3 seconds (what's
 * shown stays meanwhile), or when a stream that dropped is back. */
async function openChat(sel, again = false) {
  const key = keyOf(sel);
  clearTimeout(reread);
  if (!(await readChat(sel, again))) return;
  const now = route(), c = chat;
  if (!now || keyOf(now) !== key) return;
  if (c.state === "ok" || watched !== key) watch(now);
  if (c.lost) reread = setTimeout(() => chat === c && c.state === "error" && openChat(route(), true), 3000);
}

/** Open the stream again if it has been quiet too long to be open. */
function awake() {
  if (!document.hidden && shown !== undefined && Date.now() - heardAt > QUIET) watch(route(), true);
}

/** The page is seen again: a stream that dropped is opened at once, not when the browser
 * gets to it, and so is one the phone may have cut while the page was hidden. */
function seen() {
  if (document.hidden) return void (hiddenAt = Date.now());
  const slept = hiddenAt && Date.now() - hiddenAt > ASLEEP;
  hiddenAt = 0;
  if (shown !== undefined && stream && (slept || stream.readyState !== EventSource.OPEN)) watch(route(), true);
}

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
