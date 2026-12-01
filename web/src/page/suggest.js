// The message Claude Code suggests sending the chat's agent next (the `suggestion` event),
// faint in the empty message box. Tab (or →, or its button) puts it in the box as ordinary
// text, to edit or send: it's never sent from here. Esc puts it away.
"use strict";

const suggest = {
  text: "", // the one heard last for what's shown, "" for none
  away: false, // Esc put it away, or a message was sent: until it goes, or another comes
  said: "", // the one a screen reader heard last
  key: "", // the key that took it, while it's down
};
const COARSE = matchMedia("(pointer: coarse)"); // app.css's touch rules

const saidEl = h("div", { class: "hear", id: "suggested", role: "status", "aria-live": "polite" });
document.body.append(saidEl);

/** The box's part of the dock: the textarea, and what's suggested over it. */
function boxEl(placeholder, off) {
  return h("div", { class: "box", id: "box" },
    h("textarea", { rows: "1", id: "say", placeholder, "data-ph": placeholder, "aria-label": placeholder, disabled: off, enterkeyhint: "send" }),
    h("div", { class: "suggest", id: "suggest", "aria-hidden": "true", hidden: true }));
}
/** Its "Tab", which is also the button a finger presses. Not one of Tab's own stops: Tab in the box is it. */
function takeEl() {
  return h("button", { class: "take", id: "take", type: "button", tabindex: "-1", "aria-label": "Use the suggested message", hidden: true },
    h("span", { class: "kbd" }, "Tab"), h("span", { class: "use" }, "Use"));
}

/** What the empty box shows, "" for nothing: not while something else is asked for there,
 * nor over a prompt that comes first. */
function suggested() {
  const ta = $("say");
  if (!ta || ta.disabled || ta.value || suggest.away || act.instead) return "";
  return act.prompt && act.prompt.who !== "reviewer" ? "" : suggest.text;
}

/** Draw what's suggested, or that nothing is. The box keeps its label and what's in it. */
function drawSuggest() {
  const ta = $("say"), over = $("suggest");
  if (!ta || !over) return;
  const text = suggested(), was = over.hidden ? "" : over.textContent;
  if (text !== was) {
    const toEnd = keepEnd();
    over.textContent = text;
    over.hidden = $("take").hidden = !text;
    $("box").classList.toggle("suggests", !!text);
    ta.placeholder = text ? "" : ta.dataset.ph;
    toEnd(); // one of two lines is taller
  }
  if (text && text !== suggest.said) {
    suggest.said = text;
    saidEl.textContent = COARSE.matches ? `Suggested message: ${text}` : `Suggested message: ${text}. Tab takes it, Escape puts it away.`;
  } else if (!suggest.text) suggest.said = saidEl.textContent = "";
}

/** The watched agent's suggestion, or null once it's gone. */
function heardSuggestion(e) {
  let s;
  try { s = JSON.parse(e.data); } catch (err) { return; }
  const text = typeof s === "string" ? s : "";
  if (text !== suggest.text) suggest.away = false;
  suggest.text = text;
  drawSuggest();
}

/** Put it in the box, the cursor at its end. Whether there was one. */
function takeSuggestion() {
  const text = suggested(), ta = $("say");
  if (!text) return false;
  ta.value = text;
  ta.focus();
  ta.setSelectionRange(text.length, text.length);
  if (act.hint) {
    act.hint = null;
    drawHint();
  }
  sized();
  return true;
}
/** Put it away until it goes, or another comes. Whether there was one. */
function putAway() {
  const was = suggested();
  if (!was) return false;
  suggest.away = true;
  drawSuggest();
  return true;
}
/** What's shown is another chat, whose own isn't heard yet. */
function noSuggestion() {
  Object.assign(suggest, { text: "", away: false, key: "" });
  drawSuggest();
}

/** A key in the box that takes it: Tab or →, with nothing held. Whether it did; the same
 * key, held on, does nothing more. */
function takesSuggestion(e) {
  if (e.target.id !== "say" || !["Tab", "ArrowRight"].includes(e.key)) return false;
  if (e.shiftKey || e.ctrlKey || e.altKey || e.metaKey || e.isComposing || e.keyCode === 229) return false;
  if (e.repeat) return suggest.key === e.key;
  suggest.key = takeSuggestion() ? e.key : "";
  return !!suggest.key;
}
document.addEventListener("keyup", (e) => {
  if (e.key === suggest.key) suggest.key = "";
});
document.addEventListener("click", (e) => {
  if (e.target.closest("#take")) takeSuggestion();
});
