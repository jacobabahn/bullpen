// The drawers: a task's Diff beside the chat, and its Tour in the chat's place (tour.js
// draws it and does what's pressed in it).
"use strict";

function openDrawer(kind, on) {
  const sel = on || route();
  const from = act.drawer ? act.drawer.from : placeNow();
  act.drawer = { kind, key: keyOfTask(sel), t: aimOf(sel), where: whereNow(), state: "loading", steps: {}, from,
    at: null, seen: new Set(), box: {}, saving: false, focusSay: false, ticked: null }; // a tour's: tour.js
  if (kind === "tour") return void (drawDrawer(), readTour(true));
  drawDrawer();
  $("drawer").querySelector(".drawer-b").focus({ preventScroll: true }); // so the arrows scroll it
  readDiff();
}

function closeDrawer() {
  const { from } = act.drawer;
  act.drawer = null;
  letGo($("drawer"));
  drawDrawer();
  from();
}

async function readDiff() {
  const d = act.drawer, sel = d.t;
  const out = await read(`/api/diff/${enc(sel.repo)}/${enc(sel.id)}`);
  if (act.drawer !== d) return;
  Object.assign(d, out.ok ? { state: "ok", data: out.body } : { state: "error", error: out.error });
  drawDrawer();
}

function drawDrawer() {
  const d = act.drawer;
  if (!d || d.where !== whereNow()) return overlay("drawer", null);
  if (d.kind === "tour") return drawTour(d, route());
  const sel = d.t;
  const r = rowFor(sel);
  const title = `${sel.id}'s change`;
  let body;
  if (d.state === "loading") body = [h("p", { class: "dim" }, "Reading its diff…")];
  else if (d.state === "error") body = [h("p", { class: "bad" }, d.error)];
  else body = diffBody(d.data, sel);
  const old = $("drawer"), top = old ? old.querySelector(".drawer-b").scrollTop : 0;
  const on = document.activeElement, was = old && old.contains(on) ? on.dataset : null;
  overlay("drawer", h("aside", { class: "drawer on", id: "drawer", "aria-label": title },
    h("div", { class: "drawer-h" }, h("span", {}, title), h("span", { class: "sp" }),
      r && r.task.diffstat ? h("span", { class: "num dim" }, r.task.diffstat) : "",
      h("button", { class: "btn icon-btn ghost", type: "button", "data-close": "drawer", "aria-label": "Close" }, "✕")),
    h("div", { class: "drawer-b", tabindex: "-1", role: "group", "aria-label": title }, body)));
  const now = $("drawer"), box = now.querySelector(".drawer-b");
  box.scrollTop = top;
  if (was || (!old && onPage())) drawerPlace(was || {}).focus({ preventScroll: true });
}

/** Where the keyboard goes in the drawer that's open: the control it was on (by its data-),
 * else what scrolls. */
function drawerPlace(was) {
  const el = $("drawer"), at = ["tour", "tick", "ask", "uncomment", "to", "file", "close", "scroll"].find((k) => k in was);
  return el && ((at && el.querySelector(`[data-${at}="${was[at]}"]`)) || el.querySelector(".drawer-b, [data-scroll]") || el);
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
