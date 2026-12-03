// Starts the page, and what the person does that isn't an action (act.js): picking what's
// shown, opening a tool line (its keys are keys.js's, the theme themes.js's). Last: the scripts before it are what it uses.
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
  const side = e.target.closest("#side [data-side]");
  if (side) return pressSide(side, e.altKey);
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

let shownMission = false;

function picked() {
  const sel = route();
  if (shown === undefined || shown !== keyOf(sel) || shownMission !== onMission()) {
    shown = keyOf(sel);
    shownMission = onMission();
    shownView = sel && sel.view;
    chat = null;
    resetActs();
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
    noWorking(); // nor is it heard in >_
    promptGone();
    const typed = $("say") ? $("say").value : "", back = placeNow();
    drawMain();
    if ($("say")) $("say").value = typed;
    sized();
    drawConfirm();
    drawDrawer();
    back(); // to >_, pressed by keyboard
    watch(sel);
  }
}

function openHome() {
  if (location.hash.length > 1 || matchMedia("(max-width: 720px)").matches) return;
  history.replaceState(null, "", MISSION);
}

readFold();
$("groups").addEventListener("scroll", markBeyond, { passive: true });
window.addEventListener("resize", markBeyond);
window.addEventListener("hashchange", picked);
document.addEventListener("visibilitychange", seen);
window.addEventListener("pageshow", (e) => e.persisted && watch(route(), true)); // back from where the browser kept it: its stream is closed
window.addEventListener("online", () => watch(route(), true));
setInterval(awake, 10 * 1000);
setInterval(drawSide, 30 * 1000); // ages and the clock move on
openHome();
picked();
pageBack();
readFleet();
