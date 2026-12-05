// A thread's header: one bar saying what's shown (its mark, its title, and a small line:
// its ID, where it stands, the model), whose chat it is (Worker/Reviewer), >_, and the ⋯
// menu (Open in Rex, Drop). What there is to decide is the strip's (strip.js).
"use strict";

let menuOn = false; // the ⋯ menu is open

/** Whose chat is shown, when Worker/Reviewer is there to say it. */
const hasReview = (r) => !!(r && r.kind === "task" && r.task.review && typeof r.task.review === "object");

function header(sel, r) {
  const t = (r && r.task) || {};
  const st = r ? r.status : "", two = hasReview(r), term = sel.view === "term";
  const who = isCoordId(sel.id) ? "worker" : sel.who;
  const title = r ? r.title : sel.id;
  const model = !two && who === "reviewer" ? "" : who === "reviewer" ? t.review.model : t.worker_model || t.model;
  const about = [h("span", { class: "id" }, sel.id),
    h("span", { class: `status ${statusClass(st)}` }, r ? (r.kind === "task" ? STATUS[st] || st : COORD[st]) : "Not running now"),
    model ? h("span", {}, upper(model)) : "",
    names(title, sel.repo) ? "" : h("span", {}, sel.repo),
    roleFor(sel, r) ? h("span", {}, roleFor(sel, r)) : ""].filter(Boolean);
  const kind = r ? markFor(r) : "done";
  return h("header", { class: "head" }, showSideBtn(), lanes.chief.sel ? toMissionEl() : null,
    h("a", { class: "back", href: "#", "aria-label": "All coordinators and tasks" }, svg(ICON.back)),
    h("span", { class: "head-mark" }, mark(kind)),
    h("div", { class: "head-main" },
      h("h1", { class: "head-title", title }, title),
      h("div", { class: "head-sub" }, mark(kind), h("div", { class: "about", title: about.map((el) => el.textContent).join(" · ") }, about))),
    h("div", { class: "head-acts" },
      two ? h("span", { class: "seg", role: "group", "aria-label": "Whose chat", "data-m": "whose" },
        ["worker", "reviewer"].map((w) => h("a", { href: hashOf(sel.repo, sel.id, w, sel.view), "data-m": `whose ${w}`, "aria-current": w === who ? "page" : false }, upper(w)))) : null, // not "": patched in, it would move the rest, and what's moved loses the keyboard
      h("button", { class: "btn icon-btn", type: "button", "data-m": "term", "aria-pressed": String(term), "aria-label": "The pane's screen",
        title: term ? "Back to the chat" : "The pane's screen" }, h("span", { class: "mono" }, ">_")),
      moreEl(r)));
}

/** Beside the chief: back to the fleet, with what needs you or stopped on it, as the sidebar's
 * counts have them, for the sidebar may be hidden. */
function toMissionEl() {
  const n = tally(rows), waits = KINDS.slice(0, 2).filter((k) => n[k]), words = waits.map((k) => countWords(k, n[k])).join(", ");
  return h("a", { class: "btn ghost to-mission", href: MISSION, "data-m": "to-mission", title: "Back to Mission (m, esc)",
    "aria-label": words ? `Back to Mission: ${words}` : "Back to Mission", "aria-keyshortcuts": "m" },
    svg(ICON.back), h("span", {}, "Mission"), waits.map((k) => h("span", { class: `chip ${k}`, "data-m": k }, h("i"), h("span", { class: "num" }, n[k]))));
}

function statusClass(st) {
  return { needs: "needs", blocked: "needs", stopped: "stopped", ready: "ready", finished: "ready", review: "review" }[st] || "";
}

/** Does a title name a repository, as a word of its own ("bullpen's coordinator")? */
function names(title, repo) {
  const word = repo.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return new RegExp(`(^|[^\\w-])${word}($|[^\\w-])`, "i").test(title);
}

/** Whose chat this is, where nothing else says: a coordinator that isn't in the snapshot,
 * a reviewer's chat with no Worker/Reviewer over it. */
function roleFor(sel, r) {
  if (isCoordId(sel.id)) return r ? "" : "Coordinator";
  return sel.who === "reviewer" && !hasReview(r) ? "Reviewer" : "";
}

/** ⋯ and its menu: Open in Rex for an agent that's running (on the Mac: it moves the Rex
 * app), and Drop for a task that has it; null with neither. */
function moreEl(r) {
  const rex = r && MAC && (r.kind === "coordinator" || ["review", "needs", "triage", "working"].includes(r.status));
  const drop = r && r.kind === "task" && ["todo", "stopped", "ready", "finished"].includes(r.status);
  const items = [
    rex ? actBtn(r, "Open in Rex", "go", "", "bullpen go --switch: the Rex app shows its pane") : "",
    drop ? actBtn(r, "Drop", "drop", "danger") : ""].filter(Boolean);
  if (!items.length) return null;
  for (const b of items) {
    b.setAttribute("role", "menuitem");
    b.setAttribute("tabindex", "-1");
  }
  const dropping = runningOn(r) === "drop";
  return h("div", { class: "more", "data-m": "more" },
    h("button", { class: "btn ghost icon-btn", type: "button", id: "more", "data-m": "more-btn", title: dropping ? DOING.drop : "More",
      "aria-label": dropping ? `More (${DOING.drop})` : "More", "aria-haspopup": "menu", "aria-expanded": String(menuOn), "aria-controls": "menu" },
      dropping ? mark("working") : svg(ICON.more)),
    h("div", { class: "menu", id: "menu", role: "menu", "aria-label": "More", hidden: !menuOn }, items));
}

// ---------- drawing it again ----------
/** The header and the strip again (the snapshot changed, an action started or ended), in
 * place: what's pressed, the keyboard's place and the open menu aren't lost to it. */
function drawHead() {
  if (onMission()) return drawMission();
  drawChief();
  const sel = lanes.main.sel, old = document.querySelector(".head");
  if (!sel || !old) return;
  const on = document.activeElement, inMenu = !!on && !!on.closest("#menu");
  const toEnd = keepEnd(lanes.main), r = rowFor(sel);
  patch(old, header(sel, r));
  drawStrip(r);
  toEnd();
  if (!$("more")) menuOn = false;
  letGoDisabled();
  if (inMenu && onPage() && $("more")) (menuItems()[0] || $("more")).focus(); // what it was on went
}

/** A button that has the keyboard and can't be pressed any more gives it back to the page:
 * keys pressed on it would go nowhere. */
function letGoDisabled() {
  const on = document.activeElement;
  if (on && on.disabled && on.closest(".head, #strip")) on.blur();
}

// ---------- the ⋯ menu ----------
const menuItems = () => [...document.querySelectorAll("#menu button:not(:disabled)")];

/** Open or close it; closed, the keyboard goes from it back to ⋯. */
function openMenu(on) {
  if (on === menuOn || (on && !$("more"))) return;
  const held = $("menu") && $("menu").contains(document.activeElement);
  menuOn = on;
  if (!on && held) $("more").focus({ preventScroll: true });
  drawHead();
  if (on) (menuItems()[0] || $("more")).focus({ preventScroll: true });
}

/** A key of the menu's: the arrows go round what's in it, or open it from ⋯, and Shift+Tab
 * goes back to ⋯. Whether it was one. */
function menuKey(e) {
  if (!menuOn) {
    if (e.key !== "ArrowDown" || e.target.id !== "more") return false;
    openMenu(true);
    return true;
  }
  if (e.key === "Tab" && e.shiftKey && $("menu").contains(e.target)) {
    openMenu(false);
    return true;
  }
  const all = menuItems(), i = all.indexOf(document.activeElement), n = all.length;
  const to = { ArrowDown: all[(i + 1) % n], ArrowUp: all[(i < 1 ? n : i) - 1], Home: all[0], End: all[n - 1] }[e.key];
  if (to) to.focus();
  return !!to;
}

document.addEventListener("click", (e) => {
  if (e.target.closest("#more")) return openMenu(!menuOn);
  const term = e.target.closest('.head [data-m="term"], .chief-h [data-m="term"]'), L = term && laneOf(term);
  if (L && L.sel) toView(L, L.sel.view === "term" ? "chat" : "term");
  const link = e.target.closest("a[data-view]");
  if (link && !e.metaKey && !e.ctrlKey && !e.shiftKey) {
    e.preventDefault();
    toView(laneOf(link), link.dataset.view);
  }
});

/** Show the lane's chat or its screen: the address says which, but for the chief's beside a
 * chat, whose address is the chat's. */
function toView(L, view) {
  const sel = L.sel;
  if (!sel || sel.view === view) return;
  if (L === lanes.chief && !onMission()) {
    chief.view = view;
    return picked();
  }
  location.hash = hashOf(sel.repo, sel.id, isCoordId(sel.id) ? "worker" : sel.who, view);
}
document.addEventListener("pointerdown", (e) => {
  if (menuOn && !e.target.closest(".more")) openMenu(false);
});
document.addEventListener("focusout", (e) => { // the keyboard went elsewhere (Tab, ⌘K, the list of keys, a question)
  if (menuOn && e.target.closest(".more") && e.relatedTarget && !e.relatedTarget.closest(".more")) openMenu(false);
});
