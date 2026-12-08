// Starts the page, and what the person does that isn't an action (act.js): picking what's
// shown, opening a tool line (its keys are keys.js's, the theme themes.js's). Last: the scripts before it are what it uses.
// picked shows what the address names, and the chief's column beside it when that's on
// (lanes.js): each lane that shows something else reads its chat and opens its stream; the
// chief's stays as it is from Mission to a chat and back. It runs again when anything it
// depends on changes: the snapshot, the main part's width (resize), the chief's column hidden
// or shown. A lane's turn (turnLane) is "new" (another chat, or none before), "view" (the same
// agent's chat or >_: the chat is kept, the stream opened again for the screen or without it,
// and what's typed stays), "same", "off" or "none".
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
  const earlier = e.target.closest(".btn.earlier");
  if (earlier) return void readEarlier(laneOf(earlier));
  if (e.target.closest("#jump")) return openPalette(true);
  const agents = e.target.closest("#side [data-agents]");
  if (agents) return pressAgents(agents, e.detail === 0);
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
  const sel = route(), mission = onMission();
  if (mission) chief.view = sel.view;
  const main = turnLane(lanes.main, mission ? null : sel);
  const ch = turnLane(lanes.chief, mission || chiefBeside() ? { repo: "", id: "chief", who: "worker", view: chief.view } : null);
  if (shown === undefined || shown !== keyOf(sel) || shownMission !== mission) {
    shown = keyOf(sel);
    shownMission = mission;
    resetActs();
    const revealed = revealShown();
    noteScroll();
    drawMain();
    if (ch === "view") viewTurned(lanes.chief);
    drawSide(); // after drawMain: a phone's list is drawn once it's seen
    if (revealed) showRow();
  } else {
    if (main === "view") viewTurned(lanes.main);
    if (ch === "view") viewTurned(lanes.chief);
    if (ch === "new" || ch === "off") placeChief();
  }
  for (const [L, t] of [[lanes.main, main], [lanes.chief, ch]]) {
    if (!L.sel && L !== lead()) stopLane(L);
    else if (t === "new") {
      if (!L.stream) watch(L); // a new page hears at once; its chat's stream is opened once that's read
      openChat(L);
    } else if (!L.stream || L.aim !== aimFor(L)) watch(L);
  }
  typedBack();
}

function turnLane(L, sel) {
  const was = L.sel;
  L.sel = sel;
  const t = !sel ? (was ? "off" : "none") : !was || keyOf(was) !== keyOf(sel) ? "new" : was.view !== sel.view ? "view" : "same";
  if (t === "new" || t === "off") freshLane(L);
  return t;
}

function viewTurned(L) {
  L.screen = null;
  L.prompt = null; // the stream opened again sends it, if it's still there
  noWorking(L); // nor is it heard in >_
  promptGone(L);
  const box = my(L, "say"), typed = box ? box.value : "", back = placeNow();
  if (L === lanes.chief) {
    $("chief").replaceWith(chiefEl());
    drawLane(L);
  } else drawMain();
  if (my(L, "say")) my(L, "say").value = typed;
  sized(L);
  drawConfirm();
  drawDrawer();
  back(); // to >_, pressed by keyboard
}

function placeChief() {
  const grid = $("main").querySelector(".mgrid"), on = !!lanes.chief.sel;
  if (!grid || on === !!$("chief")) return;
  if (on) {
    grid.append(chiefGrip(), chiefEl());
    drawLane(lanes.chief);
  } else {
    letGo($("chief"));
    $("chief").remove();
    $("chief-grip").remove();
  }
  grid.classList.toggle("two", on);
  drawHead();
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
window.addEventListener("pageshow", (e) => e.persisted && watchAgain());
window.addEventListener("online", watchAgain);
window.addEventListener("resize", picked);
setInterval(awake, 10 * 1000);
setInterval(drawSide, 30 * 1000); // ages and the clock move on
openHome();
picked();
pageBack();
readFleet();
