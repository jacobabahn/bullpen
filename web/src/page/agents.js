// A working task's sub-agents in the sidebar (docs/subagents.md): a quiet badge with their
// count in its age's place, which opens one indented line each under the task, and closes
// them again. Nothing opens by itself, and with the last one gone its lines and badge go.
"use strict";

const subsOpened = new Set();
const countShown = new Map();
const SUB_OUT_MS = 160;
const ROW_OUT_MS = 220;

const taskKey = (r) => `${r.repo}/${r.id}`;
const subsWords = (n) => `${n} agent${n === 1 ? "" : "s"}`;

function forgetSubs(rows) {
  const running = new Set(rows.filter((r) => r.agents && r.agents.length).map(taskKey));
  for (const k of subsOpened) if (!running.has(k)) subsOpened.delete(k);
  for (const k of countShown.keys()) if (!running.has(k)) countShown.delete(k);
}

function slotEl(r) {
  return h("span", { class: "slot" }, ageEl(r));
}

function agentsEls(r, key) {
  const n = r.agents.length, open = n > 0 && subsOpened.has(taskKey(r)), id = `subs-${key}-${r.id}`.replace(/[^\w-]/g, "_");
  if (n) countShown.set(taskKey(r), n);
  const shown = countShown.get(taskKey(r)) || 1;
  const badge = h("button", { class: n ? "badge" : "badge none", type: "button", "data-agents": taskKey(r), "data-k": `agents ${key} ${r.id}`,
    "aria-expanded": n ? String(open) : false, "aria-controls": n ? id : false, tabindex: n ? false : "-1", "aria-hidden": n ? false : "true",
    "aria-label": `${subsWords(shown)} running: ${open ? "hide" : "show"} them`, "aria-describedby": n && cardFor === taskKey(r) ? "subcard" : false },
  h("span", { class: "pill" }, h("span", {}, subsWords(shown)), svg(ICON.chev)));
  return [badge, h("div", { class: open ? "subs open" : "subs", id, role: "group", "aria-label": `${r.id}'s sub-agents` },
    h("div", { class: "subs-in" }, r.agents.map(subEl)))];
}

const doingWords = (a) => (a.doing ? a.doing[0].toLowerCase() + a.doing.slice(1) : "");

function subEl(a) {
  const doing = doingWords(a);
  return h("div", { class: "sub", "data-m": `sub ${a.id}`, title: [a.role, a.doing].filter(Boolean).join(" · ") },
    h("div", { class: "sub-in" }, mark("working"), h("span", { class: "role" }, a.role), h("span", { class: "doing" }, doing),
      h("span", { class: "el" }, ago(stamp(a.at)))));
}

function pressAgents(b, fromKeys) {
  const k = b.dataset.agents, box = $("groups");
  if (!subsOpened.delete(k)) subsOpened.add(k);
  hideCard(true);
  if (fromKeys) box.classList.add("still");
  drawSide();
  if (fromKeys) requestAnimationFrame(() => requestAnimationFrame(() => box.classList.remove("still")));
}

function leavesSlowly(node) {
  const is = (c) => node.nodeType === 1 && node.classList.contains(c), row = is("ib");
  if (!is("sub") && !row) return false;
  if (node.classList.contains("leaving")) return true;
  if (matchMedia("(prefers-reduced-motion: reduce)").matches || getComputedStyle(node).visibility !== "visible" || !node.getClientRects().length) return false;
  node.classList.add("leaving");
  if (row) collapseRow(node);
  setTimeout(() => {
    if (node.classList.contains("leaving")) node.remove();
    else for (const a of node.getAnimations()) a.cancel();
  }, (row ? ROW_OUT_MS : SUB_OUT_MS) + 40);
  return true;
}

function collapseRow(node) {
  const shut = { height: "0px", paddingTop: "0px", paddingBottom: "0px", borderTopWidth: "0px", opacity: 0 };
  node.animate([{ height: `${node.offsetHeight}px`, opacity: 1 }, { opacity: 0, offset: 0.7 }, shut],
    { duration: ROW_OUT_MS, easing: "cubic-bezier(0.23, 1, 0.32, 1)", fill: "forwards" });
}
