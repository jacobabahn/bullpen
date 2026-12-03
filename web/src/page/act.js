// Acting from the page: the task's actions and the confirms they ask first, and what
// the person presses and types. Each action posts to the server, which runs the board's
// bullpen command for it (act.rs): a quick one answers with what it said; a slow one
// (accept, drop, start, resume, tour, sending a tour's comments) answers at once, its mark
// spins, and what it said comes as a `done` event. The prompt cards are in cards.js, the
// composer in composer.js, what both send in sends.js, the Diff drawer in drawers.js, the
// Tour in tour.js.
"use strict";

const act = {
  prompt: null, // the watched agent's prompt (the `prompt` event's card), or null
  pressed: {}, // prompt ID -> {key, sending, sent}
  refused: "", // why the last press was refused: said with the prompt there then, until it goes
  running: new Map(), // "repo/id" -> the slow action this page started, until its done: {action, id (once the server took it), early}
  hint: null, // {text, warn}: what's said under the box in place of its usual words
  instead: false, // "No, and tell Claude…" was pressed: the composer asks what instead
  confirm: null, // an accept's or a drop's question, asked first (askFirst)
  drawer: null, // {kind: diff|tour, key, state, data, error, steps, from}, and a tour's own (tour.js)
  drafts: {}, // "repo/id" -> what's typed in its reply line
  went: 0, // how many times the prompt shown has gone: a press answered after that is about one gone
};
const enc = encodeURIComponent;
const isCoordId = (id) => /^c\d+$/.test(id);
const keyOfTask = (sel) => `${sel.repo}/${sel.id}`;
const actUrl = (sel, action) => (sel.ask ? `/api/act/chief/asks/${enc(sel.id)}/${action}` : isChief(sel) ? `/api/act/chief/${action}`
  : `/api/act/${enc(sel.repo)}/${enc(sel.id)}/${action}`);
const whoOf = (sel) => (isCoordId(sel.id) ? "coordinator" : isChief(sel) ? "chief" : sel.who);
const MAC = !/iPhone|iPad|iPod|Android/i.test(navigator.userAgent);
const DOING = { accept: "Accepting…", drop: "Dropping…", start: "Starting…", resume: "Resuming…", tour: "Writing a tour…", send: "Sending comments…", up: "Starting…" };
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

function resetActs() {
  promptGone();
  noSuggestion();
  noWorking();
  working.said = false;
  Object.assign(act, { prompt: null, hint: null, instead: false, confirm: null, drawer: null });
  overlay("confirm", null);
  overlay("drawer", null);
}

/** The prompt shown has gone, and what was said of a press on it goes too: it isn't the next one's. */
function promptGone() {
  act.refused = "";
  act.went++;
}

/** The watched agent's prompt, or null once it's gone. */
function heardPrompt(e) {
  let p;
  try { p = JSON.parse(e.data); } catch (err) { return; }
  act.prompt = p && typeof p === "object" ? p : null;
  if (!act.prompt) promptGone();
  drawItems(false);
  drawKeys();
  drawHint();
  drawSuggest();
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
  const sel = route();
  if (sel && keyOfTask(sel) === k) {
    if (d.action === "drop" && d.force) askFirst("drop", sel, { force: true, error: d.error });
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
  const d = act.drawer, sel = route(), ta = $("say");
  let turned = false; // the box on or off, or a coordinator's card here or gone
  if (sel && ta) {
    turned = ta.disabled !== offFor(sel);
    ta.disabled = offFor(sel);
    sized();
    drawHint();
  }
  if (sel && $("col")) turned = turned || asksFor(rowFor(sel)) !== !!$("col").querySelector("[data-reply]");
  if (turned) drawSends(false);
  if (d && d.kind === "tour" && d.data && d.data.state === "writing" && sel) {
    const r = rowFor(sel), run = r && r.task && r.task.tour;
    if (run && run.state && run.state !== "writing") readTour(false);
  }
  drawConfirm();
}

/** An element of the main view laid over the chat (the confirm, a drawer), or none. */
function overlay(id, el) {
  const old = $(id);
  if (el && old) old.replaceWith(el);
  else if (el) $("main").append(el);
  else if (old) old.remove();
}

// ----- the task's actions (their buttons are the strip's and the header's ⋯) -----
/** Run an action on what's shown, or on `on` ({repo, id}: a row of Mission's). */
async function run(action, body, on) {
  const sel = on || route();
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
  const sel = route();
  if (!sel) return;
  if (action === "diff" || action === "tour") return openDrawer(action);
  if (action === "accept" || action === "drop") {
    askFirst(action, sel);
    return drawConfirm();
  }
  if (action === "go") return void run("go", { who: sel.who });
  run(action);
}

// ----- the confirm, in the board's words (bullpen_core::confirm, on each task) -----
const READ = 1000; // how long a question that changed is there before a key says yes to it

/** Ask before an accept or a drop of the task shown (or of a row of Mission's): the
 * question is that task's, as it is now ({action, key, t, where, status, force, error}),
 * asked where the page is, and the keyboard goes back (`from`) to where it was. `drawn` is what it says, `changed` when that last changed while it showed,
 * `downs` when the Space or Enter that's down on its yes went down, by key (keys.js). */
function askFirst(action, sel, more) {
  const r = rowFor(sel);
  const from = act.confirm ? act.confirm.from : placeNow();
  act.confirm = { action, key: keyOfTask(sel), t: aimOf(sel), where: whereNow(), status: r && r.status, from, drawn: "", changed: -Infinity, downs: new Map(), ...more };
}

/** The question, or null once it's not to be asked: the page has gone elsewhere, or its
 * task isn't as it was when it was asked (ready, say). */
function confirmEl() {
  const c = act.confirm, r = c.where === whereNow() && rowFor(c.t);
  const all = r && (c.force || r.status === c.status) && r.confirm;
  const q = all && (c.force ? all.force : c.action === "accept" ? all.accept : all.drop);
  if (!q || !q.ask) return null;
  const verb = c.force ? "Drop anyway" : c.action === "drop" ? "Drop" : r.status === "finished" ? "Close" : "Accept";
  return h("div", { class: q.risky ? "confirm on risky" : "confirm on", id: "confirm", role: "dialog", "aria-label": `${verb} ${r.id}` },
    h("h4", {}, `${r.id}: ${q.ask}`),
    c.error ? h("p", { class: "bad" }, c.error) : "",
    h("p", {}, r.title),
    h("div", { class: "row-b" },
      h("button", { class: "btn", type: "button", "data-confirm": "no" }, "Cancel"),
      h("button", { class: q.risky ? "btn red" : "btn go", type: "button", "data-confirm": "yes" }, verb)));
}

/** All a question says: itself, and the task's risk and its review's verdict. */
function saidBy(el) {
  const { risk: level, review } = rowFor(act.confirm.t).task;
  return el.outerHTML + JSON.stringify([level, review && review.verdict]);
}

function drawConfirm() {
  const c = act.confirm, old = $("confirm");
  if (!c) return overlay("confirm", null);
  const el = confirmEl();
  if (!el) return closeConfirm();
  const said = saidBy(el), first = !c.drawn;
  if (!first && said !== c.drawn) unread();
  c.drawn = said;
  if (old && el.outerHTML === old.outerHTML) return; // as it is: keep its focus
  const on = document.activeElement, was = old && old.contains(on) ? on.dataset.confirm : "";
  overlay("confirm", el);
  // one that asks by itself (to drop anyway) isn't answered by the next Enter; nor does one take what's being typed
  const typing = (c.force && typedInto(on)) || typingOn(performance.now());
  if (first || !old) typing || el.querySelector(`[data-confirm=${c.force ? "no" : "yes"}]`).focus();
  else if (was) el.querySelector(`[data-confirm=${was}]`).focus();
}

/** What the question says may not have been read: a key says yes to it in a moment. */
function unread() {
  act.confirm.changed = performance.now();
}
/** Is a press made then too soon after the question changed to be an answer to it? */
const tooSoon = (at) => at - act.confirm.changed < READ;
/** When a press of yes that isn't the mouse's was made: when its key went down, so one that
 * was waiting behind a redraw is too soon, and a Space held over it; a screen reader's has no
 * key. With both down the click is the Enter's, which clicks as it goes down; the earlier
 * says when, so nothing pressed meanwhile makes a held Space an answer. */
function pressedAt(e) {
  const { downs } = act.confirm, key = ["Enter", " "].find((k) => downs.has(k));
  const at = key ? Math.min(...downs.values()) : e.timeStamp;
  downs.delete(key);
  return at;
}

function closeConfirm() {
  const c = act.confirm;
  act.confirm = null;
  letGo($("confirm"));
  drawConfirm();
  c.from();
}

/** y: yes to the question on screen, for the task it names, as it was read. Never to drop
 * anyway, and not while the page may not know how things are. */
function sayYes(e) {
  const c = act.confirm;
  if (c.force || !live || act.running.has(c.key) || tooSoon(e.timeStamp)) return false;
  confirmed(true);
  return true;
}

function confirmed(yes) {
  const c = act.confirm, el = c && confirmEl();
  if (!c) return;
  const asked = el && saidBy(el) === c.drawn; // what's on screen is still what there is to answer
  closeConfirm();
  if (!yes || !asked) return;
  if (c.action === "accept" && act.drawer && act.drawer.kind === "tour") closeDrawer(); // accepted from its end
  const on = c.where === "mission" ? c.t : undefined;
  if (c.ask) run("yes", undefined, { repo: "", id: c.ask, ask: true });
  else if (c.force) run("drop", { force: true }, on);
  else run(c.action, undefined, on);
}

// ----- what the person does -----
document.addEventListener("click", (e) => {
  const t = e.target;
  const btn = t.closest("[data-act]");
  if (btn) return void (btn.disabled || choose(btn.dataset.act));
  const opt = t.closest("[data-press]");
  if (opt) return void (opt.disabled || press(opt.dataset.press, opt.dataset.prompt, opt.dataset.label));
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
  if (f.id === "composer") {
    e.preventDefault();
    sendTell();
  } else if (f.dataset && f.dataset.reply) {
    e.preventDefault();
    sendReply(f);
  }
});

document.addEventListener("input", (e) => {
  if (e.target.id === "say") {
    if (act.hint) {
      act.hint = null;
      drawHint();
    }
    sized();
  }
  const form = e.target.closest && e.target.closest("[data-reply]");
  if (form) act.drafts[form.dataset.reply] = e.target.value;
});
