// The card a working task's sub-agents badge shows while its lines are closed (docs/subagents.md):
// on hover with a fine pointer, or keyboard focus, a line a sub-agent, its time counting on,
// anchored to the badge and kept in the viewport. It goes on a press, a leave or a blur.
"use strict";

const CARD_WAIT = 400;
const CARD_NEAR = 300;
const CARD_GAP = 6;
const CARD_EDGE = 8;
const BADGE = "#side .task > .badge[data-agents]";

const fineHover = matchMedia("(hover: hover) and (pointer: fine)");
const subCard = h("div", { class: "subcard", id: "subcard", role: "tooltip" });
document.body.append(subCard);
let cardFor = null;
let cardHid = -Infinity;
let cardWait = 0;
let cardTick = 0;

const badgeOf = (key) => [...document.querySelectorAll(BADGE)].find((b) => b.dataset.agents === key);
const rowWithSubs = (key) => rows.find((r) => r.status === "working" && taskKey(r) === key && r.agents.length && !subsOpened.has(key));

function cardEls(r) {
  const age = ago(r.since);
  return [h("div", { class: "ch", "data-m": "card head" }, `${subsWords(r.agents.length)} on ${r.id}${age ? ` · working ${age}` : ""}`),
    ...r.agents.map((a) => h("div", { class: "cl", "data-m": `card ${a.id}` }, mark("working"), h("span", { class: "role" }, a.role),
      h("span", { class: "doing" }, doingWords(a)), h("span", { class: "el" }, span(Date.now() - stamp(a.at)))))];
}

function showCard(key, atOnce) {
  clearTimeout(cardWait);
  const r = rowWithSubs(key);
  if (!r) return;
  const instant = atOnce || cardFor !== null || performance.now() - cardHid < CARD_NEAR;
  if (cardFor !== key) describes(cardFor, false);
  cardFor = key;
  patchKids(subCard, cardEls(r));
  subCard.classList.toggle("instant", instant);
  placeCard();
  if (cardFor !== key) return;
  subCard.classList.add("on");
  describes(key, true);
  clearInterval(cardTick);
  cardTick = setInterval(drawCard, 1000);
}

function hideCard(atOnce) {
  clearTimeout(cardWait);
  if (cardFor === null) return;
  describes(cardFor, false);
  cardFor = null;
  cardHid = performance.now();
  clearInterval(cardTick);
  subCard.classList.toggle("instant", atOnce);
  subCard.classList.remove("on");
}

function describes(key, on) {
  const b = key && badgeOf(key);
  if (b && on) b.setAttribute("aria-describedby", "subcard");
  else if (b) b.removeAttribute("aria-describedby");
}

function drawCard() {
  if (cardFor === null) return;
  const r = rowWithSubs(cardFor);
  if (!r) return hideCard(false);
  patchKids(subCard, cardEls(r));
  placeCard();
}

function placeCard() {
  const b = badgeOf(cardFor), pill = b && b.querySelector(".pill");
  const at = pill && pill.getClientRects().length ? pill.getBoundingClientRect() : null, list = $("groups").getBoundingClientRect();
  if (!at || at.bottom <= list.top || at.top >= list.bottom) return hideCard(true);
  const w = subCard.offsetWidth, ht = subCard.offsetHeight, mid = (at.left + at.right) / 2;
  const left = Math.max(CARD_EDGE, Math.min(innerWidth - w - CARD_EDGE, mid - w / 2));
  const above = at.bottom + CARD_GAP + ht > innerHeight - CARD_EDGE && at.top - CARD_GAP - ht >= CARD_EDGE;
  subCard.style.left = `${Math.round(left)}px`;
  subCard.style.top = `${Math.round(above ? at.top - CARD_GAP - ht : at.bottom + CARD_GAP)}px`;
  subCard.style.transformOrigin = `${Math.round(mid - left)}px ${above ? "100%" : "0"}`;
  subCard.dataset.side = above ? "above" : "below";
}

document.addEventListener("mouseover", (e) => {
  const b = e.target.closest(BADGE);
  if (!b || b.contains(e.relatedTarget) || !fineHover.matches || b.dataset.agents === cardFor) return;
  const key = b.dataset.agents;
  clearTimeout(cardWait);
  if (cardFor !== null || performance.now() - cardHid < CARD_NEAR) showCard(key, false);
  else cardWait = setTimeout(() => showCard(key, false), CARD_WAIT);
});
document.addEventListener("mouseout", (e) => {
  const b = e.target.closest(BADGE);
  if (!b || b.contains(e.relatedTarget)) return;
  clearTimeout(cardWait);
  if (cardFor === b.dataset.agents && !b.matches(":focus-visible")) hideCard(false);
});
document.addEventListener("focusin", (e) => {
  const b = e.target.closest && e.target.closest(BADGE);
  if (b && b.matches(":focus-visible")) showCard(b.dataset.agents, true);
});
document.addEventListener("focusout", (e) => {
  const b = e.target.closest && e.target.closest(BADGE);
  if (b && cardFor === b.dataset.agents && !b.matches(":hover")) hideCard(false);
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && cardFor !== null) hideCard(true);
});
$("groups").addEventListener("scroll", () => cardFor !== null && placeCard(), { passive: true });
window.addEventListener("resize", () => cardFor !== null && placeCard());
