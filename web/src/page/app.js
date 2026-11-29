// Starts the page, and what the person does that isn't an action (act.js): picking what's
// shown, ⌘K, opening a tool line, the theme. Last: the scripts before it are what it uses.
"use strict";

// ---------- what the person does ----------
document.addEventListener("click", (e) => {
  const tools = e.target.closest("[data-tools] > button");
  if (tools) {
    const box = tools.parentElement, id = box.dataset.tools;
    if (opened.has(id)) opened.delete(id);
    else opened.add(id);
    box.classList.toggle("open", opened.has(id));
    tools.setAttribute("aria-expanded", String(opened.has(id)));
    return;
  }
  if (e.target.closest("#earlier")) return void readEarlier();
  if (e.target.closest("#jump")) return openPalette(true);
  if (e.target.closest("#theme")) return toggleTheme();
  const side = e.target.closest("#side [data-side]");
  if (side) return pressSide(side, e.altKey);
  const on = e.target.closest('#side a[aria-current="page"]'); // pressed while shown, its address is the same
  if (on) return keepLast(route());
  const pick = e.target.closest(".pal-row");
  if (pick) {
    if (e.metaKey || e.ctrlKey || e.shiftKey) return openPalette(false); // the link's own new tab
    e.preventDefault();
    return goTo(pal.picks[pick.dataset.pick].row);
  }
  if (e.target.id === "veil") openPalette(false);
});

$("pal-in").addEventListener("input", (e) => {
  pal.q = e.target.value;
  pal.i = 0;
  drawPalette();
});

document.addEventListener("keydown", (e) => {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    return openPalette(!pal.on);
  }
  if (pal.on) {
    const picks = pal.picks || [];
    if (e.key === "Escape") openPalette(false);
    else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && picks.length) {
      e.preventDefault();
      pal.i = (pal.i + (e.key === "ArrowDown" ? 1 : -1) + picks.length) % picks.length;
      drawPalette();
    } else if (e.key === "Enter" && picks[pal.i]) {
      e.preventDefault();
      goTo(picks[pal.i].row);
    }
    return;
  }
  if (sideKey(e)) return e.preventDefault();
  const typing = e.target.closest && e.target.closest("input, textarea, [contenteditable]");
  if (e.key === "n" && !typing && !e.metaKey && !e.ctrlKey && !e.altKey) goTo(nextNeeding());
});

function toggleTheme() {
  const root = document.documentElement;
  const now = root.dataset.theme || (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
  root.dataset.theme = now === "dark" ? "light" : "dark";
  try { localStorage.setItem("theme", root.dataset.theme); } catch (e) { /* kept for this visit only */ }
}

/** Keep the coordinator the person went to, to open a page with no address on. */
function keepLast(sel) {
  if (sel && isCoordId(sel.id)) keep("last", { repo: sel.repo, id: sel.id });
}

function picked() {
  const sel = route();
  if (shown === undefined || shown !== keyOf(sel)) {
    // the page's own choice (openFirst), as it's made or loaded again, isn't the person's
    const own = choosing || (shown === undefined && history.state && history.state.first);
    if (sel) unaddressed = false;
    if (!own) keepLast(sel);
    shown = keyOf(sel);
    shownView = sel && sel.view;
    chat = null;
    resetActs(sel);
    paneScreen = null;
    const revealed = revealShown();
    noteScroll();
    drawMain();
    drawSide(); // after drawMain: a phone's list is drawn once it's seen
    if (revealed) showRow();
    if (!sel || !stream) watch(sel); // a new page hears at once; its chat's stream is opened once that's read
    if (sel) openChat(sel);
  } else if (sel && sel.view !== shownView) {
    // the chat or >_ for the same agent: the chat is kept, the stream opened again for the screen or without it
    shownView = sel.view;
    paneScreen = null;
    act.prompt = null; // the stream opened again sends it, if it's still there
    promptGone();
    const typed = $("say") ? $("say").value : "";
    drawMain();
    if ($("say")) $("say").value = typed;
    sized();
    drawConfirm();
    drawDrawer();
    watch(sel);
  }
}

/** A page opened with no address goes to a coordinator's chat, once there's a snapshot
 * that says which are alive (or, when none has in 3 seconds, without); a phone's stays on
 * the list. */
let unaddressed = !route();
let guessing; // the timer that stops waiting
let waited = false; // it has
let choosing = false; // the page is opening one itself
function openFirst() {
  if (!unaddressed || !fleet || fleet.error) return;
  const stay = route() || matchMedia("(max-width: 720px)").matches;
  const c = stay ? null : firstCoordinator(sections, oneOf(kept("last")), waited);
  if (c === undefined) {
    guessing = guessing || setTimeout(() => { waited = true; openFirst(); }, 3000);
    return;
  }
  unaddressed = false;
  clearTimeout(guessing);
  if (!c) return;
  history.replaceState({ first: true }, "", hashOf(c.repo, c.id, "worker")); // in its place: Back doesn't come here again
  choosing = true;
  picked();
  choosing = false;
}

readFold();
try {
  const t = localStorage.getItem("theme");
  if (t === "light" || t === "dark") document.documentElement.dataset.theme = t;
} catch (e) { /* the system's theme */ }
$("groups").addEventListener("scroll", markBeyond, { passive: true });
window.addEventListener("resize", markBeyond);
window.addEventListener("hashchange", picked);
document.addEventListener("visibilitychange", seen);
window.addEventListener("pageshow", (e) => e.persisted && watch(route(), true)); // back from where the browser kept it: its stream is closed
window.addEventListener("online", () => watch(route(), true));
setInterval(awake, 10 * 1000);
setInterval(drawSide, 30 * 1000); // ages move on
picked();
readFleet();
