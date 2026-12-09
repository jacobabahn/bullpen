// The chats the page shows at once, a lane each: the one the address names, in the main part,
// and the chief's, in its column, on Mission and beside a chat (docs/web.md, A chat beside the
// chief). Each lane has its own chat, event stream, composer, working line, suggestion, prompt
// and >_, and the scripts that draw or hear them are given the lane. Its elements' IDs start
// with its prefix ("" for the main part's, "chief-" for the chief's: my(L, "say")), and an
// element is the chief's when it's in #chief. Which lanes are on is app.js's (picked).
// A lane: sel, what it shows ({repo, id, who, view}), null when it's off; chat, its chat
// ({key, state, items, more, source, why, agent, cursor, transcript, error, lost, turn});
// stream, its event stream, opened for aim (its query, but where it got to) on the chat
// `watched`, lastId its last event's (one opened again goes on from there), heardAt when it was
// last heard (the server pings every 15 s), retry and reread the timers that open it and read
// the chat again; screen, >_'s as the `screen` events last brought it; prompt, its agent's
// prompt (the `prompt` event's card); working and suggest, working.js's and suggest.js's.
// The lead lane's stream hears what's for the whole page (the snapshot, an action's end): the
// main part's, but on Mission, where only the chief's chat is shown, the chief's. laneNow is
// the one the keyboard is in, or else the main part's.
"use strict";

function newLane(pre) {
  return {
    pre,
    sel: null,
    chat: null,
    stream: null,
    aim: undefined,
    watched: undefined,
    lastId: "",
    heardAt: 0,
    retry: 0,
    reread: 0,
    screen: null,
    prompt: null,
    pressed: {}, // prompt ID -> {key, sending, sent}
    chosen: {},
    refused: "", // why the last press was refused: said with the prompt there then, until it goes
    went: 0, // how many times the prompt shown has gone: a press answered after that is about one gone
    hint: null, // {text, warn}: what's said under the box in place of its usual words
    instead: false, // "No, and tell Claude…" was pressed: the composer asks what instead
    working: { on: null, soon: null, said: false, ended: false },
    suggest: { text: "", away: false, said: "" },
  };
}
const lanes = { main: newLane(""), chief: newLane("chief-") };

const lanesOn = () => [lanes.main, lanes.chief].filter((L) => L.sel);
const laneOf = (el) => (el && el.closest && el.closest("#chief") ? lanes.chief : lanes.main);
const my = (L, id) => $(L.pre + id);
const lead = () => (lanes.main.sel || !lanes.chief.sel ? lanes.main : lanes.chief);
const laneShowing = (key) => lanesOn().find((L) => keyOf(L.sel) === key) || null;
const laneReading = (key) => lanesOn().find((L) => L.chat && L.chat.key === key && L.chat.state === "ok") || null;
function laneNow() {
  const on = document.activeElement;
  return (on && on.closest && on.closest("#chief")) || !lanes.main.sel ? lanes.chief : lanes.main;
}
const isBox = (el) => !!el && !!el.matches && el.matches(".composer textarea");

function freshLane(L) {
  L.chat = null;
  L.screen = null;
  promptGone(L);
  noSuggestion(L);
  noWorking(L);
  Object.assign(L, { prompt: null, hint: null, instead: false });
  L.working.said = false;
}

function stopLane(L) {
  if (L.stream) L.stream.close();
  clearTimeout(L.retry);
  clearTimeout(L.reread);
  Object.assign(L, { stream: null, aim: undefined, watched: undefined, lastId: "" });
}
