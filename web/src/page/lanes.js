// The chats the page shows at once, a lane each: the one the address names, in the main part,
// and the chief's, in its column, on Mission and beside a chat (docs/web.md, A chat beside the
// chief). Each lane has its own chat, event stream, composer, working line, suggestion, prompt
// and >_, and the scripts that draw or hear them are given the lane. Its elements' IDs start
// with its prefix ("" for the main part's, "chief-" for the chief's), and an element is the
// chief's when it's in #chief. Which lanes are on is app.js's (picked).
"use strict";

function newLane(pre) {
  return {
    pre,
    sel: null, // what it shows ({repo, id, who, view}), or null: it's off
    chat: null, // its chat: {key, state, items, more, source, why, agent, cursor, transcript, error, lost, turn}
    stream: null, // its event stream
    aim: undefined, // what that stream was opened for (its query, but where it got to)
    watched: undefined, // the key of the chat it watches
    lastId: "", // its last event's id: one opened again goes on from there
    heardAt: 0, // when it was last heard, or opened: the server pings it every 15 s
    retry: 0, // the timer that opens a refused stream again
    reread: 0, // the timer that reads a chat again that couldn't be
    screen: null, // >_'s, as the `screen` events last brought it: {key, lines, at, prompt, error}
    prompt: null, // its agent's prompt (the `prompt` event's card), or null
    pressed: {}, // prompt ID -> {key, sending, sent}
    refused: "", // why the last press was refused: said with the prompt there then, until it goes
    went: 0, // how many times the prompt shown has gone: a press answered after that is about one gone
    hint: null, // {text, warn}: what's said under the box in place of its usual words
    instead: false, // "No, and tell Claude…" was pressed: the composer asks what instead
    working: { on: null, soon: null, said: false, ended: false }, // working.js
    suggest: { text: "", away: false, said: "" }, // suggest.js
  };
}
const lanes = { main: newLane(""), chief: newLane("chief-") };

const lanesOn = () => [lanes.main, lanes.chief].filter((L) => L.sel);
/** The lane an element is in. */
const laneOf = (el) => (el && el.closest && el.closest("#chief") ? lanes.chief : lanes.main);
/** One of a lane's elements, by its ID without the prefix ("say", "col", "scroll"). */
const my = (L, id) => $(L.pre + id);
/** The lane whose stream hears what's for the whole page (the snapshot, an action's end): the
 * main part's, but on Mission, where only the chief's chat is shown, the chief's. */
const lead = () => (lanes.main.sel || !lanes.chief.sel ? lanes.main : lanes.chief);
/** The lane that shows this chat (keyOf), or null. */
const laneShowing = (key) => lanesOn().find((L) => keyOf(L.sel) === key) || null;
/** The lane whose chat is read as this one (its chat's key), or null. */
const laneReading = (key) => lanesOn().find((L) => L.chat && L.chat.key === key && L.chat.state === "ok") || null;
/** The lane the keyboard is in, or else the main part's (on Mission, the chief's). */
function laneNow() {
  const on = document.activeElement;
  return (on && on.closest && on.closest("#chief")) || !lanes.main.sel ? lanes.chief : lanes.main;
}
/** Is this the message box of a lane? */
const isBox = (el) => !!el && !!el.matches && el.matches(".composer textarea");

/** What it was showing is over: its chat, its screen, and what was heard of its agent. */
function freshLane(L) {
  L.chat = null;
  L.screen = null;
  promptGone(L);
  noSuggestion(L);
  noWorking(L);
  Object.assign(L, { prompt: null, hint: null, instead: false });
  L.working.said = false;
}

/** It's off: its stream is closed, and one opened again starts afresh. */
function stopLane(L) {
  if (L.stream) L.stream.close();
  clearTimeout(L.retry);
  clearTimeout(L.reread);
  Object.assign(L, { stream: null, aim: undefined, watched: undefined, lastId: "" });
}
