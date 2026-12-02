// The tour (g), in the chat's place: a task's guided tour one step at a time. Each step's
// title, note and what to check (an amber box) beside its code, which is from git
// (`/api/tour/…?step=N`, `bullpen tour --step`), never the agent's text; the person's
// draft comments under it (`bullpen tour-comment`, so the board's stepper has the same).
// After the last step, the end: every check as a tick list, the comments, and Send
// comments (`tour --send`) or Accept. Where the person is is kept with the drafts (`tour
// --at`), so it opens again there, on the page or the board. Ticks are the page's own, per
// tour, in this browser. It's act.drawer (kind "tour"): drawers.js opens and closes it.
"use strict";

const TOUR_ICON = {
  check: '<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6.2" fill="none" stroke="currentColor" stroke-width="1.6"/><path d="M8 4.8v3.8M8 11.1v.1" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>',
  tick: '<svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.4l3 3 6-6.6" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/></svg>',
};
const tourSteps = (d) => (d.data && d.data.steps) || [];
const tourEnd = (d) => tourSteps(d).length + 1; // the step number of the end
const onTourEnd = (d) => d.at === tourEnd(d);

/** The tour; with none yet, or one that failed (start), Tour starts writing one, which
 * opens once written. Read again (a comment saved), it stays where it is. */
async function readTour(start) {
  const d = act.drawer, sel = route();
  const out = await read(`/api/tour/${enc(sel.repo)}/${enc(sel.id)}`);
  if (act.drawer !== d) return;
  if (!out.ok) Object.assign(d, { state: "error", error: out.error });
  else {
    Object.assign(d, { state: "ok", data: out.body });
    if (start && (out.body.state === "none" || out.body.state === "failed")) {
      d.data.state = "writing";
      run("tour");
    }
    if (tourSteps(d).length && d.at == null && d.data.state !== "writing") {
      const at = Math.min(Math.max(Number(out.body.at) || 1, 1), tourEnd(d));
      for (let n = 1; n < at; n++) d.seen.add(n); // behind the place it opens at
      goStep(at, true);
      return;
    }
    if (d.at > tourEnd(d)) d.at = tourEnd(d);
  }
  drawDrawer();
}

/** Go to step n (or the end): kept as the person's place, its code read, the next one's too. */
function goStep(n, opening) {
  const d = act.drawer, sel = route();
  if (!d || d.kind !== "tour" || !tourSteps(d).length) return;
  n = Math.min(Math.max(n, 1), tourEnd(d));
  if (n === d.at && !opening) return;
  if (d.at != null) d.seen.add(d.at);
  d.at = n;
  drawDrawer();
  post(actUrl(sel, "place"), { step: n }); // a convenience: a place not kept opens at the last one kept
  readStep(n);
  readStep(n + 1);
}

/** Step n's code, once. */
async function readStep(n) {
  const d = act.drawer, sel = route();
  if (n < 1 || n >= tourEnd(d) || d.steps[n]) return;
  d.steps[n] = { loading: true };
  const out = await read(`/api/tour/${enc(sel.repo)}/${enc(sel.id)}?step=${n}`);
  if (act.drawer !== d) return;
  d.steps[n] = out.ok ? out.body : { error: out.error };
  if (d.at === n) drawDrawer();
}

/** The drafts on step n of this tour, or every draft (the end lists them all). */
function draftsOn(d, n) {
  const all = (d.data && d.data.drafts) || [];
  return n == null ? all : all.filter((c) => c.step === n && c.here);
}

// ---------- drawn ----------
function tourEl(d, sel) {
  const r = rowFor(sel), steps = tourSteps(d), t = d.data || {};
  const where = !steps.length || d.at == null ? "" : onTourEnd(d) ? "the end" : `step ${d.at} of ${steps.length}`;
  return h("section", { class: "tour on", id: "drawer", "aria-label": `${sel.id}'s tour` },
    h("div", { class: "tour-h" },
      h("button", { class: "btn icon-btn ghost", type: "button", "data-close": "drawer", "aria-label": "Back to the chat", title: "Back to the chat (esc)" }, svg(ICON.back)),
      h("div", { class: "tour-t" }, h("h2", {}, (r && r.title) || sel.id),
        h("div", { class: "tour-sub" }, h("b", {}, sel.id), ` · Tour${where ? `, ${where}` : ""}`))),
    steps.length && d.at != null ? marksEl(d) : "",
    d.state === "loading" ? tourWords(h("p", { class: "dim" }, "Reading its tour…"))
      : d.state === "error" ? tourWords(h("p", { class: "bad" }, d.error))
      : t.state === "writing" ? tourWords(h("p", { class: "plain" }, h("span", { class: "spinning" }, mark("working")), " A tour is being written. It opens here once it's written."))
      : t.state === "none" ? tourWords(h("p", { class: "dim" }, "No tour yet."))
      : !steps.length ? tourWords(failedEl(t) || h("p", { class: "dim" }, "This tour has no steps."))
      : onTourEnd(d) ? endEl(d, sel, r) : stepEl(d),
    steps.length && d.at != null ? footEl(d) : "");
}

/** What's said in place of a tour, in its space. */
function tourWords(...said) {
  return h("div", { class: "tour-b words" }, said);
}

function failedEl(t) {
  if (t.state === "failed") return h("p", { class: "bad" }, `Its tour failed${t.why ? `: ${t.why}` : ""}.`);
  if (t.state === "stale") return h("p", { class: "warnline" }, `This tour is of older code: ${t.why || "the code changed since"}.`);
  return null;
}

function marksEl(d) {
  return h("nav", { class: "tour-marks", "aria-label": "Steps" }, tourSteps(d).map((st) => {
    const here = st.n === d.at, seen = d.seen.has(st.n);
    return h("button", { type: "button", "data-to": st.n, "data-s": here ? "here" : seen ? "seen" : "",
      "aria-current": here ? "step" : false, "aria-label": `Step ${st.n}: ${st.title || ""}${here ? "" : seen ? " (seen)" : ""}`,
      title: `${st.n}. ${st.title || ""}` }, h("i", {}));
  }));
}

function stepEl(d) {
  const st = tourSteps(d)[d.at - 1], note = h("div", { class: "say" });
  note.innerHTML = st.html || ""; // escaped by the server's markdown.rs
  const check = st.check_html ? h("div", { class: "say" }) : null;
  if (check) check.innerHTML = st.check_html;
  const box = d.box[d.at];
  return h("div", { class: "tour-b step-on" },
    h("div", { class: "tour-note" },
      failedEl(d.data),
      h("h3", {}, st.title || ""),
      note,
      check ? h("div", { class: "tour-check", role: "note", "aria-label": "What to check" }, svg(TOUR_ICON.check), check) : "",
      draftsOn(d, d.at).map((c) => draftEl(c, false)),
      box != null ? h("div", { class: "tour-say" },
        h("label", { for: "tour-say" }, "Your comment on this step"),
        h("textarea", { id: "tour-say", rows: 3, spellcheck: "true", "aria-describedby": "tour-say-how" }),
        h("div", { class: "row-b" },
          h("button", { class: "btn go", type: "button", "data-tour": "add", disabled: d.saving || false }, "Add comment"),
          h("button", { class: "btn ghost", type: "button", "data-tour": "cancel" }, "Cancel"),
          h("span", { class: "dim small", id: "tour-say-how" }, "⏎ adds it, shift+⏎ a new line"))) : ""),
    codeEl(d.steps[d.at]));
}

function draftEl(c, all) {
  return h("div", { class: "tour-draft" },
    h("div", { class: "tour-draft-t" }, all ? h("b", {}, `Step ${c.step}: ${c.title || ""}`) : null, h("span", {}, c.text)),
    h("button", { class: "btn ghost small-btn", type: "button", "data-uncomment": c.id, "aria-label": `Remove comment ${c.id}`, title: "Remove it" }, "Remove"));
}

function codeEl(got) {
  if (!got || got.loading) return h("div", { class: "tour-code" }, h("p", { class: "dim" }, "Reading its code…"));
  if (got.error) return h("div", { class: "tour-code" }, h("p", { class: "bad" }, got.error));
  const files = (got.change && got.change.files) || [];
  const hunks = files.reduce((n, f) => n + (f.hunks || []).length, 0);
  return h("div", { class: "tour-code", tabindex: "-1", role: "group", "aria-label": "Its code" },
    files.length ? files.map(fileCode) : h("p", { class: "dim" }, (got.change && got.change.note) || "No code: its worktree is gone."),
    files.length > 1 || hunks > 1 ? h("div", { class: "tour-more", hidden: true }, h("span", {},
      `${plural(files.length, "file")}, ${plural(hunks, "hunk")} in this step: scroll for the rest`)) : "");
}

const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

/** A file's hunks as lines with their numbers in the new file (a removed line has none),
 * on green and red; lines don't wrap, the box scrolls sideways. */
function fileCode(f) {
  const body = [];
  for (const hk of f.hunks || []) {
    const m = /^@@ -\d+(?:,\d+)? \+(\d+)/.exec(hk.at || "");
    let n = m ? Number(m[1]) : null; // a line's number in the new file, where the hunk says
    body.push(h("div", { class: "ln hh" }, h("span", { class: "g" }), h("span", { class: "s" }), h("span", {}, hk.at)));
    for (const l of hk.lines || []) {
      const k = l[0], shown = k === "-" || k === "\\" || n == null ? "" : n++;
      body.push(h("div", { class: `ln${k === "+" ? " add" : k === "-" ? " del" : k === "\\" ? " dim" : ""}` },
        h("span", { class: "g" }, shown), h("span", { class: "s" }, k === "-" ? "−" : k === "+" ? "+" : ""), h("span", {}, l.slice(1))));
    }
  }
  return h("section", { class: "code" },
    h("div", { class: "fh" }, h("span", { class: "path" }, f.path), fileTags(f)),
    body.length ? h("div", { class: "ls" }, h("div", { class: "lines" }, body))
      : h("p", { class: "dim" }, f.binary ? "A binary file." : f.untracked ? "Not tracked yet." : "No lines changed."));
}

function endEl(d, sel, r) {
  const steps = tourSteps(d), checks = steps.filter((st) => st.check), all = draftsOn(d), ticks = ticked(d, sel);
  const ready = r && r.status === "ready" && !!actionBtn("accept");
  const asked = (st) => all.some((c) => c.step === st.n && c.text === askText(st));
  return h("div", { class: "tour-b end-on" }, h("div", { class: "tour-end" },
    failedEl(d.data),
    h("h3", {}, "That's the whole change"),
    checks.length ? h("section", { class: "tour-checks" },
      h("h4", {}, "Check before accepting"),
      h("ul", {}, checks.map((st) => {
        const on = ticks.includes(st.n), text = h("span", { class: "say" });
        text.innerHTML = st.check_html || "";
        return h("li", { class: on ? "done" : "" },
          h("button", { class: "tick", type: "button", role: "checkbox", "aria-checked": String(on), "data-tick": st.n,
            "aria-label": `Checked: ${st.check}` }, h("span", { class: "box" }, on ? svg(TOUR_ICON.tick) : "")),
          h("div", { class: "what" }, text,
            h("button", { class: "to", type: "button", "data-to": st.n }, `Step ${st.n}: ${st.title || ""}`)),
          h("button", { class: "btn", type: "button", "data-ask": st.n, disabled: asked(st) || d.saving || false },
            asked(st) ? "Asked" : "Ask the worker"));
      }))) : "",
    h("section", { class: "tour-all" },
      h("h4", {}, "Your comments"),
      all.length ? all.map((c) => draftEl(c, true)) : h("p", { class: "dim" }, "No comments.")),
    h("p", { class: "dim" }, all.length ? `Send comments gives them to ${sel.id}'s worker, and its next ready is reviewed for them.`
      : ready ? `Accept merges ${sel.id}, asking first.` : ""),
    h("div", { class: "row-b" },
      all.length ? h("button", { class: "btn go", type: "button", "data-tour": "send", disabled: !!runningOn(r || sel) }, "Send comments") : "",
      ready ? h("button", { class: all.length ? "btn" : "btn go", type: "button", "data-tour": "accept", disabled: !!runningOn(r) },
        all.length ? "Accept anyway" : "Accept") : "")));
}

function footEl(d) {
  const steps = tourSteps(d), end = onTourEnd(d), next = steps[d.at]; // steps[d.at] is step d.at + 1
  return h("div", { class: "tour-f" },
    h("button", { class: "btn", type: "button", "data-tour": "back", "data-to": d.at - 1, disabled: d.at === 1, "aria-keyshortcuts": "k ArrowLeft" },
      "Back", h("kbd", {}, "k")),
    end ? "" : h("button", { class: "btn", type: "button", "data-tour": "comment", "aria-keyshortcuts": "c" }, "Comment", h("kbd", {}, "c")),
    h("span", { class: "sp" }),
    end ? "" : h("button", { class: "btn primary next", type: "button", "data-tour": "next", "data-to": d.at + 1, "aria-keyshortcuts": "j ArrowRight" },
      h("span", { class: "nx" }, next ? `Next: ${next.title || ""}` : "Next: the end"), h("kbd", {}, "j")));
}

/** Draw it in the chat's place, keeping where it was scrolled on the same step, and what's typed. */
function drawTour(d, sel) {
  const old = $("drawer"), on = document.activeElement;
  const was = old && old.contains(on) ? on.dataset : null;
  const same = old && old.dataset.at === String(d.at);
  const tops = same ? [...old.querySelectorAll(".tour-b, .tour-note, .tour-code")].map((e) => [e.className, e.scrollTop]) : [];
  const typing = on && on.id === "tour-say" ? [on.selectionStart, on.selectionEnd] : null;
  const el = tourEl(d, sel);
  el.dataset.at = String(d.at);
  overlay("drawer", el);
  for (const [cls, top] of tops) {
    const e = el.getElementsByClassName(cls.split(" ")[0])[0];
    if (e) e.scrollTop = top;
  }
  const say = $("tour-say");
  if (say) say.value = d.box[d.at] || "";
  const b = el.querySelector(".tour-b"), code = el.querySelector(".tour-code");
  const scroller = b && getComputedStyle(b).overflowY === "auto" ? b : code || b;
  if (scroller) scroller.dataset.scroll = "";
  if (typing && say) {
    say.focus({ preventScroll: true });
    say.setSelectionRange(...typing);
  } else if (d.focusSay && say) say.focus();
  else if (was || (!old && onPage())) drawerPlace(was || {}).focus({ preventScroll: true });
  d.focusSay = false;
  fitMore();
}

/** Say, at the code's foot, that there's more of it below, while there is. */
function fitMore() {
  const el = $("drawer"), more = el && el.querySelector(".tour-more");
  if (!more) return;
  const box = el.querySelector("[data-scroll]"), codes = el.querySelectorAll(".tour-code .code");
  const last = codes[codes.length - 1];
  more.hidden = !box || !last || last.getBoundingClientRect().bottom <= box.getBoundingClientRect().bottom + 1;
}
document.addEventListener("scroll", (e) => e.target.closest && e.target.closest(".tour") && fitMore(), { capture: true, passive: true });
window.addEventListener("resize", () => act.drawer && act.drawer.kind === "tour" && drawDrawer());

// ---------- what the person does ----------
/** A key in the tour: ← → j k move, c comments. Whether it was the tour's. */
function tourKey(e) {
  const d = act.drawer;
  if (!d || d.kind !== "tour" || onTop() !== "drawer" || !tourSteps(d).length || d.at == null) return false;
  const by = { ArrowRight: 1, j: 1, ArrowLeft: -1, k: -1 }[e.key];
  if (by) {
    if (!e.repeat) goStep(d.at + by);
    return true;
  }
  if (e.key === "c" && !onTourEnd(d)) {
    openSay();
    return true;
  }
  return false;
}

/** Esc in the tour: a comment being written is dropped first. Whether it was. */
function tourEscape() {
  const d = act.drawer;
  if (!d || d.kind !== "tour" || d.box[d.at] == null) return false;
  delete d.box[d.at];
  drawDrawer();
  drawerPlace({}).focus({ preventScroll: true });
  return true;
}

function openSay() {
  const d = act.drawer;
  if (d.box[d.at] == null) d.box[d.at] = "";
  d.focusSay = true;
  drawDrawer();
}

/** Save what's typed as a draft comment on the step it's on (`tour-comment`). */
async function addComment() {
  const d = act.drawer, n = d.at, text = (d.box[n] || "").trim();
  if (!text || d.saving) return;
  d.saving = true;
  drawDrawer();
  const out = await post(actUrl(route(), "comment"), { step: n, text });
  d.saving = false;
  if (act.drawer !== d) return;
  if (out.ok) delete d.box[n];
  else toast(out.error || "It wasn't saved.", true);
  await readTour(false);
}

/** Ask the worker about a check: a draft comment on its step. */
async function askAbout(n) {
  const d = act.drawer, st = tourSteps(d)[n - 1];
  if (!st || d.saving) return;
  d.saving = true;
  drawDrawer();
  const out = await post(actUrl(route(), "comment"), { step: n, text: askText(st) });
  d.saving = false;
  if (act.drawer !== d) return;
  if (!out.ok) toast(out.error || "It wasn't saved.", true);
  await readTour(false);
}
const askText = (st) => `Before this is accepted, please check: ${st.check}`;

async function removeComment(id) {
  const d = act.drawer;
  const out = await post(actUrl(route(), "uncomment"), { n: id });
  if (act.drawer !== d) return;
  if (!out.ok) toast(out.error || "It wasn't removed.", true);
  await readTour(false);
}

/** The checks ticked on this tour: kept in this browser only (and for this visit, where it keeps nothing). */
const tickKey = (d, sel) => `tour-ticks ${sel.repo}/${sel.id} ${d.data.commit || ""}`;
function ticked(d, sel) {
  if (!d.ticked) {
    const v = kept(tickKey(d, sel));
    d.ticked = Array.isArray(v) ? v : [];
  }
  return d.ticked;
}
function tick(n) {
  const d = act.drawer, sel = route(), now = ticked(d, sel);
  d.ticked = now.includes(n) ? now.filter((x) => x !== n) : [...now, n];
  keep(tickKey(d, sel), d.ticked);
  drawDrawer();
}

document.addEventListener("click", (e) => {
  const d = act.drawer, t = e.target;
  if (!d || d.kind !== "tour" || !t.closest || !t.closest("#drawer")) return;
  const b = t.closest("button");
  if (!b || b.disabled) return;
  const what = b.dataset.tour;
  if (what === "comment") return openSay();
  if (what === "add") return void addComment();
  if (what === "cancel") return void tourEscape();
  if (what === "send") return void run("send");
  if (what === "accept") {
    askFirst("accept", route());
    return drawConfirm();
  }
  if ("to" in b.dataset) return goStep(Number(b.dataset.to));
  if ("uncomment" in b.dataset) return void removeComment(Number(b.dataset.uncomment));
  if ("tick" in b.dataset) return tick(Number(b.dataset.tick));
  if ("ask" in b.dataset) return void askAbout(Number(b.dataset.ask));
});

document.addEventListener("input", (e) => {
  const d = act.drawer;
  if (e.target.id === "tour-say" && d && d.kind === "tour") d.box[d.at] = e.target.value;
});

document.addEventListener("keydown", (e) => {
  if (e.target.id !== "tour-say" || e.key !== "Enter" || e.shiftKey || e.isComposing) return;
  e.preventDefault();
  if (!e.repeat) addComment();
});
