// Acting from the page: the header's actions and the confirms they ask first, and what
// the person presses and types. Each action posts to the server, which runs the board's
// bullpen command for it (act.rs): a quick one answers with what it said; a slow one
// (accept, drop, start, resume, tour) answers at once, its mark spins, and what it said
// comes as a `done` event. The prompt cards are in cards.js, the composer in composer.js,
// the Diff and Tour drawers in drawers.js.
"use strict";

const act = {
  prompt: null, // the watched agent's prompt (the `prompt` event's card), or null
  pressed: {}, // prompt ID -> {key, sending, sent}
  refused: "", // why the last press was refused: said with the prompt there then, until it goes
  running: new Map(), // "repo/id" -> the slow action this page started, until its done: {action, id (once the server took it), early}
  sent: [], // {key, text, at}: sent from here, a faint bubble until its chat has it
  hint: null, // {text, warn}: what the composer's last send said
  instead: false, // "No, and tell Claude…" was pressed: the composer asks what instead
  confirm: null, // an accept's or a drop's question, asked first (askFirst)
  drawer: null, // {kind: diff|tour, key, state, data, error, open, steps, from}
  replied: {}, // "repo/id" -> {sending, back, sent, error}: a reply to the coordinator's question (back: the cursor goes back to its line)
  drafts: {}, // "repo/id" -> what's typed in its reply line
  sending: new Map(), // the chats whose composer's words are on their way, by key: whether the cursor goes back there
  went: 0, // how many times the prompt shown has gone: a press answered after that is about one gone
};
const enc = encodeURIComponent;
const isCoordId = (id) => /^c\d+$/.test(id);
const keyOfTask = (sel) => `${sel.repo}/${sel.id}`;
const actUrl = (sel, action) => `/api/act/${enc(sel.repo)}/${enc(sel.id)}/${action}`;
const MAC = !/iPhone|iPad|iPod|Android/i.test(navigator.userAgent);
const DOING = { accept: "Accepting…", drop: "Dropping…", start: "Starting…", resume: "Resuming…", tour: "Writing a tour…" };

const toastEl = h("div", { class: "toast", id: "toast", role: "status", "aria-live": "polite" });
document.body.append(toastEl);
let toastTimer;
function toast(text, bad) {
  toastEl.textContent = text;
  toastEl.className = bad ? "toast on bad" : "toast on";
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (toastEl.className = "toast"), bad ? 7000 : 4000);
}

/** POST an action as the page does (JSON, X-Bullpen): what the server answered. */
async function post(url, body) {
  try {
    const res = await fetch(url, {
      method: "POST", body: JSON.stringify(body || {}),
      headers: { "Content-Type": "application/json", "X-Bullpen": "1", Accept: "application/json" },
    });
    const out = await res.json().catch(() => null);
    return out || { ok: false, error: `It answered ${res.status}.` };
  } catch (e) {
    return { ok: false, error: "The server didn't answer. Is bullpen web still running?" };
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

function resetActs(sel) {
  leftBox();
  promptGone();
  Object.assign(act, { prompt: null, hint: null, instead: false, confirm: null, drawer: null });
  overlay("confirm", null);
  overlay("drawer", null);
  if (sel) act.sent = act.sent.filter((s) => s.key !== keyOf(sel) || Date.now() - s.at < 5 * 60 * 1000);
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
    if (d.action === "tour" && act.drawer && act.drawer.kind === "tour") readTour(false);
  }
  drawSide();
  drawHead();
  drawConfirm();
}

/** The snapshot changed: whether there's anything to type to, and a tour being written
 * may be written now. */
function actFleet() {
  const d = act.drawer, sel = route(), ta = $("say");
  if (sel && ta) {
    ta.disabled = offFor(sel) || act.sending.has(keyOf(sel));
    sized();
    drawHint();
  }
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

// ----- the header's actions -----
/** The task's keys as buttons, as the board has them: a ready or finished task its risk,
 * Diff, Tour, Drop and Accept; a queued one Start; a stopped one Resume; one running,
 * or a coordinator, Open in Rex (on the Mac: it moves the Rex app). */
function actions(r, sel) {
  if (!r) return [];
  const busy = (act.running.get(`${r.repo}/${r.id}`) || {}).action;
  const b = (label, action, cls, title) => h("button", { class: `btn ${cls || ""}`, type: "button", "data-act": action,
    disabled: !!busy, title: title || `Key: ${keyFor(action)}`, "aria-keyshortcuts": keyFor(action) || false }, busy === action ? [mark("working"), DOING[action]] : label);
  const rex = MAC ? b("Open in Rex", "go", "", "bullpen go --switch: the Rex app shows its pane") : null;
  if (r.kind === "coordinator") return [rex];
  const out = [];
  const st = r.status;
  if (st === "ready" || st === "finished") {
    if (r.task.risk && r.task.risk.level) out.push(risk(r.task.risk.level, " risk", r.task.risk.why));
    out.push(b("Diff", "diff"));
    if (st === "ready") out.push(b("Tour", "tour"));
    out.push(b("Drop", "drop", "ghost danger"), b(st === "finished" ? "Close" : "Accept", "accept", "go"));
  } else if (st === "todo") out.push(b("Drop", "drop", "ghost danger"), b("Start", "start", "primary"));
  else if (st === "stopped") out.push(b("Diff", "diff"), b("Drop", "drop", "ghost danger"), b("Resume", "resume", "primary"));
  else if (st === "review") out.push(b("Diff", "diff"), b("Tour", "tour"), rex);
  else if (r.group !== "done") out.push(rex);
  return out;
}

/** Run an action on what's shown. */
async function run(action, body) {
  const sel = route();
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
  if (!out.ok) toast(out.error || "It didn't work.", true);
  else if (!out.running && out.said) toast(out.said);
  drawHead();
  drawSide();
  return out;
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

/** Ask before an accept or a drop of the task shown: the question is that task's, as it
 * is now ({action, key, status, force, error}), and the keyboard goes back (`from`) to
 * where it was. `drawn` is what it says, `changed` when that last changed while it showed,
 * `down` when the last key went down (keys.js). */
function askFirst(action, sel, more) {
  const r = rowFor(sel);
  const from = act.confirm ? act.confirm.from : placeNow();
  act.confirm = { action, key: keyOfTask(sel), status: r && r.status, from, drawn: "", changed: -Infinity, ...more };
}

/** The question, or null once it's not to be asked: another task is shown, or its own
 * isn't as it was when it was asked (ready, say). */
function confirmEl() {
  const c = act.confirm, sel = route(), r = sel && keyOfTask(sel) === c.key && rowFor(sel);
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

/** All a question says: itself, and what the header says of the task's risk and review. */
function saidBy(el) {
  const { risk: level, review } = rowFor(route()).task;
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
  // one that asks by itself (to drop anyway) isn't answered by the next Enter, nor takes what's being typed
  if (first && c.force) typedInto(on) || el.querySelector("[data-confirm=no]").focus();
  else if (first || !old) el.querySelector(`[data-confirm=${c.force ? "no" : "yes"}]`).focus();
  else if (was) el.querySelector(`[data-confirm=${was}]`).focus();
}

/** What the question says may not have been read: a key says yes to it in a moment. */
function unread() {
  act.confirm.changed = performance.now();
}
/** Is a press too soon after the question changed to be an answer to it? By when its key
 * went down, so one that was waiting behind a redraw is too, and a Space held over it. */
const tooSoon = (e) => (act.confirm.down ?? e.timeStamp) - act.confirm.changed < READ;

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
  if (c.force || !live || act.running.has(c.key) || tooSoon(e)) return false;
  confirmed(true);
  return true;
}

function confirmed(yes) {
  const c = act.confirm, el = c && confirmEl();
  if (!c) return;
  const asked = el && saidBy(el) === c.drawn; // what's on screen is still what there is to answer
  closeConfirm();
  if (!yes || !asked) return;
  if (c.force) run("drop", { force: true });
  else run(c.action);
}

// ----- what the person does -----
document.addEventListener("click", (e) => {
  const t = e.target;
  const btn = t.closest("[data-act]");
  if (btn) return void (btn.disabled || onAction(btn.dataset.act));
  const opt = t.closest("[data-press]");
  if (opt) return void (opt.disabled || press(opt.dataset.press, opt.dataset.prompt, opt.dataset.label));
  const yes = t.closest("[data-confirm]");
  if (yes) {
    const ok = yes.dataset.confirm === "yes";
    if (ok && e.detail === 0 && act.confirm && tooSoon(e)) return; // its Enter or Space (a click's detail is 1)
    return confirmed(ok);
  }
  if (t.closest("[data-close]")) return closeDrawer();
  const step = t.closest("[data-step]");
  if (step) return void openStep(Number(step.dataset.step));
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
