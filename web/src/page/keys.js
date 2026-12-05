// The page's keys: the board's letters, from anywhere but a text field, and the list of
// them (?). A letter does what the task's button for it does (strip.js, head.js), to the task
// that's open; the highlight j and k move is the keyboard's own place in the sidebar (side.js).
// Nothing here is sent to a pane. What's on top of the page takes the keys: ⌘K, then the
// list, then a menu (the themes', ⋯), then a question, then a drawer (the tour's keys are
// tour.js's). Also where the keyboard goes back
// to once one of those closes.
"use strict";

// What each letter does, by the task's button it presses (act.js's onAction).
const ACT_KEYS = { a: "accept", d: "drop", v: "diff", g: "tour", s: "start", r: "resume" };
const keyFor = (action) => Object.keys(ACT_KEYS).find((k) => ACT_KEYS[k] === action);

// The list, in its order: each key and what it does.
const KEYS = [
  ["The sidebar", [
    ["j k", "highlight the next or previous row (↓ ↑ too, once in it)"],
    ["⏎", "open the row highlighted"],
    ["h l", "close or open its section (← → too, once in it)"],
    ["alt+↑ alt+↓", "on a header: move its section"],
    ["m", "Mission: the whole fleet"],
    ["c", "the chief's message box, on Mission or beside a chat"],
    ["n", "open the next that needs you"],
    ["⌘K", "jump to any row (or ctrl-K)"],
    ["[", "hide it, or show it again"],
    ["]", "on Mission or beside a chat: hide the chief's column, or show it again"],
  ]],
  ["The task that's open", [
    ["a", "accept it, or close a finished one: asks first"],
    ["d", "drop it: asks first"],
    ["v", "its diff"],
    ["g", "its tour"],
    ["s", "start it, when it's queued"],
    ["r", "resume it, when it stopped"],
    ["i", "type to its agent"],
    ["⌘⏎", "in the message box: send it now, cutting in on what it's doing (ctrl+⏎ too)"],
    ["tab", "in the empty message box: take the message suggested (→ too)"],
  ]],
  ["The tour (g)", [
    ["→ j", "the next step, then the end"],
    ["← k", "the step before"],
    ["c", "comment on the step: ⏎ adds it, esc drops it"],
    ["esc", "back to the chat"],
  ]],
  ["Everywhere", [
    ["y", "yes to the question (not to Drop anyway)"],
    ["t", "the theme, and light or dark"],
    ["esc", "close what's open, cancel, put the suggested message away, leave the message box, or go back to Mission from beside the chief"],
    ["?", "this list"],
  ]],
];
const HELD = new Set(["j", "k", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Home", "End"]); // the keys that go on while held
const PAUSE = 2000; // typing that's cut off has stopped after this long without a key
const BURST = 500; // a key this soon after the ⏎ that sent a reply is typing on, not a letter

// ---------- where a key goes ----------
const onPage = () => !document.activeElement || document.activeElement === document.body;
/** Is what has the keyboard typed into? */
function typedInto(el) {
  return !!(el && el.closest && (el.isContentEditable || el.closest("input, textarea, select")));
}
/** What's on top of the page, which takes the keys: "jump", "list", "themes", "menu", "question", "drawer" or "". */
function onTop() {
  return pal.on ? "jump" : listEl.classList.contains("on") ? "list" : themesOn() ? "themes" : menuOn ? "menu" : act.confirm ? "question" : act.drawer ? "drawer" : "";
}

// A text field can go from under what's being typed into it (a card answered, its task
// closed): what's typed on isn't taken for letters.
let typedIn = null; // the field typed in last, until it's left
let typedAt = 0; // when, by its key's timeStamp
let pause = PAUSE; // and how long after that a key is still typing on
function noteTyped(e) {
  typedIn = e.key === "Tab" ? null : e.target;
  typedAt = e.timeStamp;
  pause = e.key === "Enter" && e.target.closest("[data-reply]") ? BURST : PAUSE;
}
// Leaving it is the person's own move (Esc, but ⌘K's; Tab; a click), never a focus the page makes.
function left() {
  typedIn = null;
}
document.addEventListener("pointerdown", left);
document.addEventListener("click", (e) => { // a tap's, or a screen reader's press: no mouse went down
  if (e.target.closest("a, button") && !e.target.closest("#composer, [data-reply]")) left();
}, true);
/** Was there typing in a field that has gone, at this time? */
function typingOn(at) {
  return !!typedIn && (!typedIn.isConnected || typedIn.disabled) && at - typedAt < pause;
}
/** Was this letter meant for the field that went? */
function cutOff(e) {
  if (!onPage()) return false;
  if (!typingOn(e.timeStamp)) {
    typedIn = null;
    return false;
  }
  typedAt = e.timeStamp; // until they stop
  pause = PAUSE;
  return true;
}

// ---------- the keys ----------
document.addEventListener("keydown", (e) => {
  const typing = typedInto(e.target);
  if (takesSuggestion(e)) return void e.preventDefault(); // the keyboard stays in the box
  if (typing) noteTyped(e);
  if (e.key === "Tab" && !e.ctrlKey && !e.metaKey && !e.altKey) left();
  pressDown(e);
  if (e.isComposing || e.keyCode === 229) return; // 229: Safari's key that ends a composition
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    if (!e.repeat) openPalette(!pal.on);
    return;
  }
  if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && !isBox(e.target)) return void e.preventDefault(); // the box's alone
  if (e.repeat && !HELD.has(e.key)) {
    const newLine = e.shiftKey && isBox(e.target);
    if (e.key === "Enter" && !newLine) e.preventDefault(); // or a held Enter presses what it's on again and again
    return;
  }
  if (pal.on) return jumpKey(e);
  if (e.key === "Escape") return void (escape(typing) && e.preventDefault());
  if (isBox(e.target) && e.key === "Enter" && !e.shiftKey) {
    e.preventDefault();
    return void sendTell(laneOf(e.target), e.metaKey || e.ctrlKey);
  }
  if (!typing && moveKey(e)) return void e.preventDefault();
  if (!typing && !e.metaKey && !e.ctrlKey && !e.altKey && tourKey(e)) return void e.preventDefault();
  if (typing || e.metaKey || e.ctrlKey || e.altKey) return;
  if (onTop() === "themes") return void (themesKey(e) && e.preventDefault());
  if (menuKey(e) || sideKey(e) || letter(e)) e.preventDefault();
});

// A press of the question's yes by Space or Enter is judged by when its key went down (act.js's
// pressedAt), so that's noted until the press has clicked or its key is up.
function pressDown(e) {
  const c = act.confirm;
  if (!c || (e.key !== " " && e.key !== "Enter") || !e.target.closest("[data-confirm=yes]")) return;
  if (e.key === "Enter" && (e.repeat || e.ctrlKey || e.altKey || e.metaKey)) return; // it doesn't click
  if (!e.repeat) c.downs.set(e.key, e.timeStamp);
  else if (!c.downs.has(e.key)) c.downs.set(e.key, -Infinity); // held since before it was on yes
}
document.addEventListener("keyup", (e) => {
  const c = act.confirm, down = c && c.downs.get(e.key);
  if (down) setTimeout(() => c.downs.get(e.key) === down && c.downs.delete(e.key)); // after a Space's click
});

/** A letter, pressed anywhere but in a text field. Whether it's one of the page's. */
function letter(e) {
  if (cutOff(e)) return false;
  const top = onTop();
  if (e.key === "?") return openList(top !== "list");
  if (top === "question" && e.key === "y") return sayYes(e);
  if (top === "menu") return Object.hasOwn(ACT_KEYS, e.key) && !!actionBtn(ACT_KEYS[e.key])?.closest("#menu") && pressAct(ACT_KEYS[e.key]);
  if (top) return false;
  if (e.key in SIDE_KEYS) return sideLetter(e.key);
  if (Object.hasOwn(ACT_KEYS, e.key)) return pressAct(ACT_KEYS[e.key]);
  if (e.key === "n") goTo(nextNeeding());
  else if (e.key === "m") return goMission();
  else if (e.key === "c") return toChief();
  else if (e.key === "t") return openThemes(true);
  else if (e.key === "i") return toBox(laneNow());
  const col = Object.values(COLS).find((c) => c.key === e.key);
  if (col) return hideCol(col, !col.hidden);
  return e.key === "n";
}

/** Do what the task's button does; nothing when it isn't there, or is disabled, or what
 * the page knows may be old (Reconnecting, an address not drawn yet). */
function pressAct(action) {
  const b = actionBtn(action);
  if (!b || b.disabled || !live || shown !== keyOf(route()) || !lanes.main.sel) return false;
  choose(action);
  return true;
}

/** Esc: close the one thing on top, or leave the text field. Whether it did. */
function escape(typing) {
  const top = onTop();
  if (!top && isBox(document.activeElement) && putAway(laneOf(document.activeElement))) return true;
  left();
  if (top === "list") openList(false);
  else if (top === "themes") openThemes(false);
  else if (top === "menu") openMenu(false);
  else if (top === "question") confirmed(false);
  else if (top === "drawer") tourEscape() || closeDrawer();
  else if (typing) document.activeElement.blur();
  else if (chief.drawer && onMission()) chiefDrawer(false);
  else if (lanes.main.sel && lanes.chief.sel) goMission();
  else return false;
  return true;
}

// ---------- the keyboard's place ----------
/** Where the keyboard is, to go back to once what's opening over the page has closed: a
 * function that goes there, if the keyboard was in what closed. A row, a button and the
 * drawer are found again after a redraw; a text field is never gone back to. */
function placeNow() {
  const on = onPage() || typedInto(document.activeElement) ? null : document.activeElement;
  const el = on && on.closest("#menu") ? $("more") : on; // the menu closes: its ⋯
  const { k, act: action, confirm: answer, m } = el ? el.dataset : {};
  const inDrawer = el && el.closest("#drawer") ? { ...el.dataset } : {};
  return () => {
    if (!onPage()) return;
    const again = k ? [...$("side").querySelectorAll("[data-k]")].find((x) => x.dataset.k === k)
      : action ? actionBtn(action)
      : m ? document.querySelector(`.head [data-m="${m}"]`)
      : answer && act.confirm ? document.querySelector(`#confirm [data-confirm="${act.confirm.force ? "no" : answer}"]`) : null;
    const to = el && el.isConnected ? el : again || drawerPlace(inDrawer);
    if (to) to.focus({ preventScroll: true });
  };
}
/** Take the keyboard out of what's closing, so it can be put back where it was. */
function letGo(el) {
  if (el && el.contains(document.activeElement)) document.activeElement.blur();
}

// ---------- the list ----------
let listFrom = null; // where the keyboard was when it opened
const listEl = h("div", { class: "veil", id: "keylist" },
  h("div", { class: "palette keylist", role: "dialog", "aria-modal": "true", "aria-label": "Keys" },
    h("div", { class: "keylist-h" }, h("span", {}, "Keys"),
      h("button", { class: "btn icon-btn ghost", type: "button", "aria-label": "Close" }, "✕")),
    h("div", { class: "keylist-b" }, KEYS.map(([name, keys]) => h("section", {}, h("h4", {}, name),
      h("dl", {}, keys.map(([ks, does]) => h("div", {},
        h("dt", {}, ks.split(" ").map((k) => h("span", { class: "kbd" }, k))), h("dd", {}, does)))))))));
document.body.append(listEl);

/** Open or close the list. The rest of the page takes nothing while it's open. */
function openList(on) {
  if (on === listEl.classList.contains("on")) return true;
  if (on) listFrom = placeNow();
  listEl.classList.toggle("on", on);
  $("app").inert = on;
  if (on) listEl.querySelector("button").focus();
  else {
    letGo(listEl);
    if (act.confirm) unread(); // it may have changed under the list
    listFrom();
  }
  return true;
}
listEl.addEventListener("click", (e) => {
  if (e.target === listEl || e.target.closest("button")) openList(false);
});
$("help").addEventListener("click", () => openList(true));
