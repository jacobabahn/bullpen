// Acting from the page: the task's actions, and what the person presses and types. Each
// action posts to the server, which runs the board's bullpen command for it (act.rs): a
// quick one answers with what it said; a slow one (accept, drop, start, resume, tour,
// sending a tour's comments) answers at once, its mark spins, and what it said comes as a
// `done` event. The prompt cards are in cards.js, the composer in composer.js, what both
// send in sends.js, the confirm in confirm.js, the Diff drawer in drawers.js, the Tour in tour.js.
"use strict";

const act = {
  running: new Map(), // "repo/id" -> the slow action this page started, until its done: {action, id (once the server took it), early}
  confirm: null, // an accept's or a drop's question, asked first (askFirst)
  drawer: null, // {kind: diff|tour, key, state, data, error, steps, from}, and a tour's own (tour.js)
  drafts: {}, // "repo/id" -> what's typed in its reply line
};
const enc = encodeURIComponent;
const isCoordId = (id) => /^c\d+$/.test(id);
const keyOfTask = (sel) => `${sel.repo}/${sel.id}`;
const actUrl = (sel, action) => (sel.ask ? `/api/act/chief/asks/${enc(sel.id)}/${action}` : isChief(sel) ? `/api/act/chief/${action}`
  : `/api/act/${enc(sel.repo)}/${enc(sel.id)}/${action}`);
const whoOf = (sel) => (isCoordId(sel.id) ? "coordinator" : isChief(sel) ? "chief" : sel.who);
const MAC = !/iPhone|iPad|iPod|Android/i.test(navigator.userAgent);
const DOING = { accept: "Accepting…", drop: "Dropping…", start: "Starting…", resume: "Resuming…", tour: "Writing a tour…", send: "Sending comments…", up: "Starting…", handoff: "Handing off…" };
const whereNow = () => (onMission() ? "mission" : keyOf(route()));
const aimOf = (r) => ({ repo: r.repo, id: r.id });

const toastEl = h("div", { class: "toast", id: "toast", role: "status", "aria-live": "polite" });
document.body.append(toastEl);
let toastTimer;
function toast(text, bad) {
  toastEl.textContent = text;
  toastEl.className = bad ? "toast on bad" : "toast on";
  placeToast();
  toastPlaces.observe($("main"), { childList: true, subtree: true, attributes: true, attributeFilter: ["style", "hidden"] });
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toastEl.className = "toast";
    toastPlaces.disconnect();
  }, bad ? 7000 : 4000);
}

/** Over the strip, not on it, wherever it is now: it may come, go or move (another task is
 * opened, the message box grows) while the toast shows. */
function placeToast() {
  const strip = document.querySelector(".strip");
  const bottom = strip ? `${Math.round(innerHeight - strip.getBoundingClientRect().top) + 8}px` : "";
  if (toastEl.style.bottom !== bottom) toastEl.style.bottom = bottom; // through the CSSOM: the page has no style attributes
}
const toastPlaces = new MutationObserver(placeToast); // watches the main part only while one shows
window.addEventListener("resize", placeToast);

/** An ID for what's sent: the server runs the first POST that has it, and no other (sends.rs). */
const newId = () => (crypto.randomUUID ? crypto.randomUUID()
  : [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, "0")).join(""));

/** POST an action as the page does (JSON, X-Bullpen): what the server answered; `lost` when
 * it isn't known whether the action ran, `bare` when the answer isn't the action's own. */
async function post(url, body) {
  const from = Date.now();
  try {
    const res = await fetch(url, {
      method: "POST", body: JSON.stringify(body || {}),
      headers: { "Content-Type": "application/json", "X-Bullpen": "1", Accept: "application/json" },
    });
    noteClock(res, from);
    const out = await res.json().catch(() => null);
    return out || { ok: false, bare: true, lost: res.ok || res.status >= 500, error: `It answered ${res.status}.` };
  } catch (e) {
    return { ok: false, lost: true, error: "The server didn't answer. Is bullpen web still running?" };
  }
}

async function read(url) {
  try {
    const res = await fetch(url, { headers: { Accept: "application/json" } });
    const body = await res.json().catch(() => null);
    if (res.ok && body) return { ok: true, body };
    return { ok: false, error: (body && body.error) || `It answered ${res.status}.` };
  } catch (e) {
    return { ok: false, error: "The server didn't answer. Is bullpen web still running?" };
  }
}

/** A row's mark, spinning while an action this page started on it runs. */
function markFor(r) {
  return act.running.has(`${r.repo}/${r.id}`) ? "working" : r.mark;
}

/** The main part shows something else: a question or a drawer over it goes. */
function resetActs() {
  Object.assign(act, { confirm: null, drawer: null });
  overlay("confirm", null);
  overlay("drawer", null);
}

/** The lane's prompt has gone, and what was said of a press on it goes too: it isn't the next one's. */
function promptGone(L) {
  L.refused = "";
  L.went++;
}

/** The lane's agent's prompt, or null once it's gone. */
function heardPrompt(L, e) {
  let p;
  try { p = JSON.parse(e.data); } catch (err) { return; }
  L.prompt = p && typeof p === "object" ? p : null;
  if (!L.prompt) promptGone(L);
  drawItems(L, false);
  drawKeys(L);
  drawHint(L);
  drawSuggest(L);
}

function heardDone(e) {
  let d;
  try { d = JSON.parse(e.data); } catch (err) { return; }
  finished(d);
}

/** A slow action ended: say what it said; a drop the worktree refused asks to drop anyway. */
function finished(d) {
  const k = `${d.repo}/${d.task}`;
  const r = act.running.get(k);
  if (!r) return; // another page's
  if (!r.id) return void r.early.push(d); // its POST isn't answered yet: whether this is its end is known then
  if (r.id !== d.act) return; // another page's, or an earlier one's
  act.running.delete(k);
  toast(d.ok ? d.said || `${d.task}: done` : `${d.task}: ${d.error}`, !d.ok);
  const sel = lanes.main.sel;
  if (sel && keyOfTask(sel) === k) {
    if (d.action === "drop" && d.force) askFirst("drop", sel, { force: true, error: d.error, at: "strip" });
    const tour = act.drawer && act.drawer.kind === "tour";
    if (d.action === "tour" && tour) readTour(false);
    if (d.action === "send" && tour) d.ok ? closeDrawer() : readTour(false); // sent: back to the chat, where it's working again
  }
  drawSide();
  drawHead();
  drawConfirm();
  if (act.drawer && act.drawer.kind === "tour") drawDrawer();
}

/** The snapshot changed: whether there's anything to type to, and a tour being written
 * may be written now. */
function actFleet() {
  const d = act.drawer, sel = lanes.main.sel;
  let turned = false; // a box on or off, or a coordinator's card here or gone
  for (const L of lanesOn()) {
    const ta = my(L, "say"), col = my(L, "col");
    if (ta) {
      turned = turned || ta.disabled !== offFor(L.sel);
      ta.disabled = offFor(L.sel);
      sized(L);
      drawHint(L);
    }
    if (col) turned = turned || asksFor(rowFor(L.sel)) !== !!col.querySelector("[data-reply]");
  }
  if (turned) drawSends(false);
  if (d && d.kind === "tour" && d.data && d.data.state === "writing" && sel) {
    const r = rowFor(sel), run = r && r.task && r.task.tour;
    if (run && run.state && run.state !== "writing") readTour(false);
  }
  drawConfirm();
}

/** An element of the main view laid over the chat or the fleet (the confirm, a drawer), or none. */
function overlay(id, el) {
  const old = $(id);
  if (el && old) old.replaceWith(el);
  else if (el) ($("main").querySelector(".mgrid") || $("main")).append(el);
  else if (old) old.remove();
}

// ----- the task's actions (their buttons are the strip's, and Open in Rex the header's ⋯) -----
/** Run an action on the chat the main part shows, or on `on` ({repo, id}: a row of Mission's, the chief). */
async function run(action, body, on) {
  const sel = on || lanes.main.sel;
  if (!sel) return null;
  const k = keyOfTask(sel), slow = action in DOING;
  const mine = { action, id: null, early: [] };
  if (slow) act.running.set(k, mine);
  drawHead();
  drawSide();
  const out = await post(actUrl(sel, action), body);
  if (slow && !out.running) act.running.delete(k);
  if (slow && out.running) {
    mine.id = out.act;
    for (const d of mine.early) finished(d);
    setTimeout(() => act.running.get(k) === mine && (act.running.delete(k), drawHead(), drawSide()), 5 * 60 * 1000);
  }
  if (!out.ok) toast(on ? `${sel.id}: ${out.error || "It didn't work."}` : out.error || "It didn't work.", true);
  else if (!out.running && out.said) toast(out.said);
  drawHead();
  drawSide();
  if (act.drawer && act.drawer.kind === "tour") drawDrawer(); // its Send and Accept, while one runs
  return out;
}

/** A button of the task's was pressed (or its letter): the ⋯ menu it may be in closes. */
function choose(action) {
  openMenu(false);
  onAction(action);
}

function onAction(action) {
  const sel = lanes.main.sel;
  if (!sel) return;
  if (action === "diff" || action === "tour") return openDrawer(action);
  if (action === "accept" || action === "drop") {
    askFirst(action, sel, { at: "strip" });
    return drawConfirm();
  }
  if (action === "go") return void run("go", { who: sel.who });
  if (action === "handoff") return openHandoff(sel);
  run(action);
}

// ----- what the person does -----
document.addEventListener("click", (e) => {
  const t = e.target;
  const btn = t.closest("[data-act]");
  if (btn) return void (btn.disabled || choose(btn.dataset.act));
  const chose = t.closest("[data-choose]");
  if (chose) return void (chose.disabled || chooseOpt(laneOf(chose), chose.dataset.choose, chose.dataset.prompt));
  const opt = t.closest("[data-press]");
  if (opt) return void (opt.disabled || press(laneOf(opt), opt.dataset.press, opt.dataset.prompt, opt.dataset.label));
  const yes = t.closest("[data-confirm]");
  if (yes) {
    const ok = yes.dataset.confirm === "yes";
    if (ok && e.detail === 0 && act.confirm && tooSoon(pressedAt(e))) return; // its Enter or Space (a click's detail is 1)
    return confirmed(ok);
  }
  if (t.closest("[data-close]")) return closeDrawer();
  const file = t.closest("[data-file]");
  if (file) {
    const el = $(`file-${file.dataset.file}`);
    if (el) el.scrollIntoView({ block: "start", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
  }
});

document.addEventListener("submit", (e) => {
  const f = e.target;
  if (f.classList.contains("composer")) {
    e.preventDefault();
    sendTell(laneOf(f));
  } else if (f.dataset && f.dataset.reply) {
    e.preventDefault();
    sendReply(f);
  }
});

document.addEventListener("input", (e) => {
  if (isBox(e.target)) {
    const L = laneOf(e.target);
    if (L.hint) {
      L.hint = null;
      drawHint(L);
    }
    sized(L);
  }
  const form = e.target.closest && e.target.closest("[data-reply]");
  if (form) act.drafts[form.dataset.reply] = e.target.value;
});
