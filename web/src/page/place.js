// Where the confirm (act.js) opens: under the header's actions, however many rows they
// take. It sets --under, which app.css's .confirm has as its top (a phone's is at the
// bottom). The header is drawn again as things change, so it's followed, not asked.
"use strict";

function placeConfirm() {
  const main = $("main"), acts = main.querySelector(".head .actions");
  if (!$("confirm") || !acts) return;
  const under = acts.getBoundingClientRect().bottom - main.getBoundingClientRect().top + 18;
  main.style.setProperty("--under", `${Math.max(64, Math.round(under))}px`); // through the CSSOM: the page has no style attributes
}

new MutationObserver(placeConfirm).observe($("main"), { childList: true }); // the header or the confirm drawn: before it's painted
window.addEventListener("resize", placeConfirm); // the sidebar's width too (showWidth)
