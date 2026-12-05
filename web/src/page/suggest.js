// The message Claude Code suggests sending the chat's agent next (the `suggestion` event),
// faint in the empty message box. Tab (or →, or its button) puts it in the box as ordinary
// text, to edit or send: it's never sent from here. Esc puts it away. Each lane's (lanes.js)
// `suggest`: {text: the one heard last for its chat, "" for none; away: Esc put it away, or a
// message was sent, until it goes or another comes; said: the one a screen reader heard last}.
// takeKey is the key that took one, while it's down.
"use strict";

let takeKey = "";
const COARSE = matchMedia("(pointer: coarse)"); // app.css's touch rules

const saidEl = h("div", { class: "hear", id: "suggested", role: "status", "aria-live": "polite" });
document.body.append(saidEl);

/** The box's part of the dock: the textarea, and what's suggested over it. */
function boxEl(L, placeholder, off) {
  return h("div", { class: "box", id: L.pre + "box" },
    h("textarea", { rows: "1", id: L.pre + "say", placeholder, "data-ph": placeholder, "aria-label": placeholder, disabled: off, enterkeyhint: "send" }),
    h("div", { class: "suggest", id: L.pre + "suggest", "aria-hidden": "true", hidden: true }));
}
/** Its "Tab", which is also the button a finger presses. Not one of Tab's own stops: Tab in the box is it. */
function takeEl(L) {
  return h("button", { class: "take", id: L.pre + "take", type: "button", tabindex: "-1", "aria-label": "Use the suggested message", hidden: true },
    h("span", { class: "kbd" }, "Tab"), h("span", { class: "use" }, "Use"));
}

/** What the empty box shows, "" for nothing: not while something else is asked for there,
 * nor over a prompt that comes first. */
function suggested(L) {
  const ta = my(L, "say");
  if (!ta || ta.disabled || ta.value || L.suggest.away || L.instead) return "";
  return L.prompt && L.prompt.who !== "reviewer" ? "" : L.suggest.text;
}

/** Draw what's suggested, or that nothing is. The box keeps its label and what's in it. */
function drawSuggest(L) {
  const ta = my(L, "say"), over = my(L, "suggest"), sug = L.suggest;
  if (!ta || !over) return;
  const text = suggested(L), was = over.hidden ? "" : over.textContent;
  if (text !== was) {
    const toEnd = keepEnd(L);
    over.textContent = text;
    over.hidden = my(L, "take").hidden = !text;
    my(L, "box").classList.toggle("suggests", !!text);
    ta.placeholder = text ? "" : ta.dataset.ph;
    toEnd(); // one of two lines is taller
  }
  if (text && text !== sug.said) {
    sug.said = text;
    saidEl.textContent = COARSE.matches ? `Suggested message: ${text}` : `Suggested message: ${text}. Tab takes it, Escape puts it away.`;
  } else if (!sug.text && sug.said) sug.said = saidEl.textContent = "";
}

/** The suggestion for the lane's agent, or null once it's gone. */
function heardSuggestion(L, e) {
  let s;
  try { s = JSON.parse(e.data); } catch (err) { return; }
  const text = typeof s === "string" ? s : "";
  if (text !== L.suggest.text) L.suggest.away = false;
  L.suggest.text = text;
  drawSuggest(L);
}

/** Put it in the box, the cursor at its end. Whether there was one. */
function takeSuggestion(L) {
  const text = suggested(L), ta = my(L, "say");
  if (!text) return false;
  ta.value = text;
  ta.focus();
  ta.setSelectionRange(text.length, text.length);
  if (L.hint) {
    L.hint = null;
    drawHint(L);
  }
  sized(L);
  return true;
}
/** Put it away until it goes, or another comes. Whether there was one. */
function putAway(L) {
  const was = suggested(L);
  if (!was) return false;
  L.suggest.away = true;
  drawSuggest(L);
  return true;
}
/** What's shown is another chat, whose own isn't heard yet. */
function noSuggestion(L) {
  Object.assign(L.suggest, { text: "", away: false });
  takeKey = "";
  drawSuggest(L);
}

/** A key in a box that takes it: Tab or →, with nothing held. Whether it did; the same
 * key, held on, does nothing more. */
function takesSuggestion(e) {
  if (!isBox(e.target) || !["Tab", "ArrowRight"].includes(e.key)) return false;
  if (e.shiftKey || e.ctrlKey || e.altKey || e.metaKey || e.isComposing || e.keyCode === 229) return false;
  if (e.repeat) return takeKey === e.key;
  takeKey = takeSuggestion(laneOf(e.target)) ? e.key : "";
  return !!takeKey;
}
document.addEventListener("keyup", (e) => {
  if (e.key === takeKey) takeKey = "";
});
document.addEventListener("click", (e) => {
  const take = e.target.closest(".take");
  if (take) takeSuggestion(laneOf(take));
});
