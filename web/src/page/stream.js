// The event stream (/events): the snapshot and what's shown, kept up to date.
"use strict";

/** Open the event stream for what's shown. One that drops reconnects by itself; one
 * the server refused (a 502 while bullpen web restarts) is opened again here. Once
 * back, the chat is read again, for what it missed. */
function watch(sel, dropped = false) {
  if (stream) stream.close();
  clearTimeout(retry);
  const key = keyOf(sel);
  let w = sel ? `?watch=${encodeURIComponent(sel.repo)}/${encodeURIComponent(sel.id)}${/^c\d+$/.test(sel.id) ? "" : "/" + sel.who}` : "";
  if (sel && sel.view === "term") w += "&screen=1";
  if (sel && chat && chat.key === key && chat.state === "ok" && chat.cursor != null) w += `&cursor=${chat.cursor}`; // what it missed meanwhile
  stream = new EventSource("/events" + w);
  const mine = stream;
  stream.onopen = () => {
    live = true;
    drawSide();
    if (dropped && sel && chat && chat.key === key) readChat(sel);
    dropped = false;
  };
  stream.onerror = () => {
    live = false;
    dropped = true;
    drawSide();
    if (mine.readyState === EventSource.CLOSED && stream === mine) retry = setTimeout(() => watch(route(), true), 3000);
  };
  stream.addEventListener("fleet", (e) => {
    live = true;
    try { setFleet(JSON.parse(e.data)); } catch (err) { /* a bad snapshot: keep the last */ }
  });
  stream.addEventListener("chat", (e) => {
    if (!chat || chat.key !== key) return;
    let data;
    try { data = JSON.parse(e.data); } catch (err) { return; }
    if (data.reset) {
      // the chat drawn again from the start (it moved to another transcript): as /api/chat has it
      Object.assign(chat, { state: "ok", items: [], more: !!data.more, source: data.source, agent: data.agent });
      pending = [];
    } else if (chat.state === "loading") return void pending.push(data.items || []);
    if (chat.state !== "ok") return;
    if (data.cursor != null) chat.cursor = data.cursor;
    merge(data.items || []);
    drawItems(false);
  });
  listenActs(stream, key);
  stream.addEventListener("screen", (e) => heardScreen(key, e.data));
}

function setFleet(f) {
  fleet = f;
  rows = rowsOf(f);
  drawSide();
  drawHead();
  actFleet();
  if (pal.on) drawPalette();
}

async function readFleet() {
  try {
    const res = await fetch("/api/fleet", { headers: { Accept: "application/json" } });
    if (res.ok && !fleet) setFleet(await res.json());
  } catch (e) { /* the stream brings it */ }
}
