// The drawers beside the chat: a task's Diff and its Tour.
"use strict";

function openDrawer(kind) {
  const sel = route();
  const from = act.drawer ? act.drawer.from : placeNow();
  act.drawer = { kind, key: keyOfTask(sel), state: "loading", open: null, steps: {}, from };
  drawDrawer();
  $("drawer").querySelector(".drawer-b").focus({ preventScroll: true }); // so the arrows scroll it
  if (kind === "diff") readDiff();
  else readTour(true);
}

function closeDrawer() {
  const { from } = act.drawer;
  act.drawer = null;
  letGo($("drawer"));
  drawDrawer();
  from();
}

async function readDiff() {
  const d = act.drawer, sel = route();
  const out = await read(`/api/diff/${enc(sel.repo)}/${enc(sel.id)}`);
  if (act.drawer !== d) return;
  Object.assign(d, out.ok ? { state: "ok", data: out.body } : { state: "error", error: out.error });
  drawDrawer();
}

/** The tour; with none yet, or one that failed (start), Tour starts writing one, which
 * opens once written. */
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
  }
  drawDrawer();
}

async function openStep(n) {
  const d = act.drawer, sel = route();
  if (!d || d.kind !== "tour") return;
  d.open = d.open === n ? null : n;
  drawDrawer();
  if (d.open == null || d.steps[n]) return;
  const out = await read(`/api/tour/${enc(sel.repo)}/${enc(sel.id)}?step=${n}`);
  if (act.drawer !== d) return;
  d.steps[n] = out.ok ? out.body : { error: out.error };
  drawDrawer();
}

function drawDrawer() {
  const d = act.drawer, sel = route();
  if (!d || !sel || d.key !== keyOfTask(sel)) return overlay("drawer", null);
  const r = rowFor(sel);
  const title = d.kind === "diff" ? `${sel.id}'s change` : `${sel.id}'s tour`;
  let body;
  if (d.state === "loading") body = [h("p", { class: "dim" }, d.kind === "diff" ? "Reading its diff…" : "Reading its tour…")];
  else if (d.state === "error") body = [h("p", { class: "bad" }, d.error)];
  else body = d.kind === "diff" ? diffBody(d.data, sel) : tourBody(d);
  const old = $("drawer"), top = old ? old.querySelector(".drawer-b").scrollTop : 0;
  const on = document.activeElement, was = old && old.contains(on) ? on.dataset : null;
  overlay("drawer", h("aside", { class: "drawer on", id: "drawer", "aria-label": title },
    h("div", { class: "drawer-h" }, h("span", {}, title), h("span", { class: "sp" }),
      d.kind === "diff" && r && r.task.diffstat ? h("span", { class: "num dim" }, r.task.diffstat) : "",
      h("button", { class: "btn icon-btn ghost", type: "button", "data-close": "drawer", "aria-label": "Close" }, "✕")),
    h("div", { class: "drawer-b", tabindex: "-1", role: "group", "aria-label": title }, body)));
  const now = $("drawer"), box = now.querySelector(".drawer-b");
  box.scrollTop = top;
  if (was || (!old && onPage())) drawerPlace(was || {}).focus({ preventScroll: true });
}

/** Where the keyboard goes in the drawer that's open: the control it was on (by its data-),
 * else what scrolls. */
function drawerPlace(was) {
  const el = $("drawer"), at = ["step", "file", "close"].find((k) => k in was);
  return el && ((at && el.querySelector(`[data-${at}="${was[at]}"]`)) || el.querySelector(".drawer-b"));
}

function diffBody(c, sel) {
  const files = (c && c.files) || [];
  const out = [];
  if (!files.length) out.push(h("p", { class: "dim" }, (c && c.note) || "No changes."));
  else {
    out.push(h("ul", { class: "files" }, files.map((f, i) => h("li", {},
      h("button", { type: "button", "data-file": i }, f.path), fileTags(f)))));
    files.forEach((f, i) => out.push(fileEl(f, `file-${i}`)));
  }
  if (c && c.cut) out.push(h("p", { class: "dim" }, "It's long: the rest is cut. bullpen diff shows it whole."));
  if (sel) out.push(h("p", { class: "dim foot" }, `From bullpen diff ${sel.id}: its branch against the base, then what isn't committed yet.`));
  return out;
}

function fileTags(f) {
  return h("span", { class: "tags num" },
    f.untracked ? "untracked" : f.binary ? "binary" : [h("span", { class: "add" }, `+${f.added}`), " ", h("span", { class: "del" }, `−${f.removed}`)],
    f.uncommitted && !f.untracked ? h("span", { class: "chip quiet" }, "not committed") : "");
}

function fileEl(f, id) {
  return h("section", { class: "file", id },
    h("div", { class: "fh" }, h("span", {}, f.path), fileTags(f)),
    (f.hunks || []).map((hk) => h("div", { class: "hunk" }, h("div", { class: "hh" }, hk.at),
      (hk.lines || []).map((l) => h("div", { class: "l " + ({ "+": "add", "-": "del" }[l[0]] || "") }, l)))));
}

function tourBody(d) {
  const t = d.data || {};
  if (t.state === "writing") return [h("p", { class: "plain" }, h("span", { class: "spinning" }, mark("working")), " A tour is being written. It opens here once it's written.")];
  if (t.state === "none") return [h("p", { class: "dim" }, "No tour yet.")];
  const out = [];
  if (t.state === "failed") out.push(h("p", { class: "bad" }, `Its tour failed${t.why ? `: ${t.why}` : ""}.`));
  if (t.state === "stale") out.push(h("p", { class: "warnline" }, `This tour is of older code: ${t.why || "the code changed since"}.`));
  for (const st of t.steps || []) {
    const open = d.open === st.n, shown = d.steps[st.n];
    const note = h("div", { class: "say note" });
    note.innerHTML = st.html || ""; // escaped by the server's markdown.rs
    out.push(h("section", { class: open ? "step open" : "step" },
      h("button", { type: "button", class: "step-h", "data-step": st.n, "aria-expanded": String(open) },
        h("span", { class: "n num" }, st.n), h("span", {}, st.title || ""), svg(ICON.chev)),
      st.files ? h("div", { class: "dim small" }, st.files) : "",
      note,
      open ? (!shown ? h("p", { class: "dim" }, "Reading its hunks…") : shown.error ? h("p", { class: "bad" }, shown.error)
        : ((shown.change && shown.change.files) || []).map((f, i) => fileEl(f, `step-${st.n}-${i}`))) : ""));
  }
  out.push(h("p", { class: "dim foot" }, "Comments on a tour stay on the board's stepper."));
  return out;
}
