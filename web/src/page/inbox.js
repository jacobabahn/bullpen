// Mission's inbox (docs/prd/mission-web.md): what needs you across repositories, in one
// list, each row acting in place with the strip's own commands and questions: a prompt's
// options, a line to reply to the coordinator's question on, Diff and Accept, Close,
// Resume. A row opens its chat on a press anywhere else. The prompts are read from
// /api/prompt as a row comes, and again after each press.
"use strict";

const INBOX_PART = { needs: 0, stopped: 0, ready: 2, finished: 2 };
const AGAIN = 1500;

const inbox = {
  prompts: new Map(), // "repo/id" -> {since, card (the prompt, or null), pressed: {key, sending, sent, instead}}
};

function inboxOf(list) {
  const part = (r) => (r.kind === "coordinator" ? 1 : INBOX_PART[r.status] ?? 3);
  return list.filter((r) => r.group === "needs").sort((a, b) => part(a) - part(b) || (a.since || Infinity) - (b.since || Infinity));
}

const readsPrompt = (r) => r.kind === "coordinator" || (r.status === "needs" && !asksFor(r));

function readPrompts(list) {
  const keys = new Set();
  for (const r of list.filter(readsPrompt)) {
    const k = keyOfTask(r), p = inbox.prompts.get(k);
    keys.add(k);
    if (!p || p.since !== r.since) readPrompt(r, { since: r.since, card: null, pressed: null });
  }
  for (const k of [...inbox.prompts.keys()]) if (!keys.has(k)) inbox.prompts.delete(k);
}

async function readPrompt(r, p) {
  const k = keyOfTask(r);
  inbox.prompts.set(k, p);
  let card = null;
  try {
    const res = await fetch(`/api/prompt/${enc(r.repo)}/${enc(r.id)}`, { headers: { Accept: "application/json" } });
    card = res.ok ? await res.json() : null;
  } catch (e) {
    card = null;
  }
  if (inbox.prompts.get(k) !== p) return;
  const was = p.card && p.card.id;
  p.card = card && typeof card === "object" && Array.isArray(card.options) ? card : null;
  if (!p.card || p.card.id !== was) p.pressed = null;
  drawMission();
}

async function pressIn(r, key, label) {
  const k = keyOfTask(r), p = inbox.prompts.get(k);
  if (!p || !p.card) return;
  p.pressed = { key, sending: true };
  drawMission();
  const out = await post(actUrl(r, "answer"), { key, prompt: p.card.id });
  if (inbox.prompts.get(k) !== p) return;
  p.pressed = out.ok ? { key, sent: true, instead: /^No, and tell/i.test(label || "") } : null;
  if (!out.ok) toast(`${r.id}: ${out.error || "it wasn't pressed"}`, true);
  drawMission();
  setTimeout(() => inbox.prompts.get(k) === p && readPrompt(r, { ...p, card: p.card }), out.ok ? AGAIN : 0);
}

function inboxEl(list) {
  const repos = new Set(list.map((r) => r.repo)).size, asks = askRows(list);
  const sub = list.length ? `across ${repos === 1 ? "1 repository" : `${repos} repositories`}, the longest waiting first` : "";
  return h("section", { class: "block inbox-b", "aria-label": "Inbox", "data-m": "inbox" },
    h("div", { class: "fh" }, h("h3", {}, "Inbox"), sub ? h("span", { class: "sub" }, sub) : ""),
    list.length || asks.length ? h("div", { class: "inbox" }, asks, list.map(inboxRow)) : h("div", { class: "calm-line" }, "Nothing needs you", h("span", {}, runningWords())));
}

function inboxRow(r) {
  const coord = r.kind === "coordinator";
  const cls = ["ib", coord ? "coordrow wash" : r.status === "needs" ? "wash" : r.status].join(" ");
  const words = wordsAboveBands(r, coord ? r.coord.text || COORD.blocked : rowWords(r));
  return h("div", { class: cls, "data-m": `ib ${keyOfTask(r)}`, "data-open": hashOf(r.repo, r.id, "worker") },
    h("span", { class: "mk" }, mark(markFor(r))),
    h("a", { class: "ib-tx", href: hashOf(r.repo, r.id, "worker"), title: [r.title, r.line].filter(Boolean).join("\n") },
      h("span", { class: "l1" }, h("span", { class: "repo" }, r.repo), coord ? "" : h("span", { class: "id" }, r.id),
        h("span", { class: "t" }, coord ? `${r.id} is blocked at a prompt` : r.title)),
      words ? h("span", { class: "d" }, coord ? words : wordsEl(r, words)) : ""),
    ageEl(r), confirmAt("inbox", r) || h("div", { class: "acts" }, inboxActs(r)),
    answerOf(r), askLines(r));
}

const cardOf = (r) => (readsPrompt(r) && (inbox.prompts.get(keyOfTask(r)) || {}).card) || null;

function wordsAboveBands(r, words) {
  const card = cardOf(r), what = card && (card.asked || [])[0], at = what && card.asked.length > 1 ? words.indexOf(`${what}: `) : -1;
  return at < 0 ? words : words.slice(0, at + what.length);
}

function inboxActs(r) {
  const btn = (label, action, cls) => {
    const busy = runningOn(r);
    return h("button", { class: `btn small ${cls || ""}`, type: "button", "data-ib": action, "data-key": keyOfTask(r), disabled: !!busy || !live },
      busy === action ? [mark("working"), h("span", {}, DOING[action])] : label);
  };
  switch (r.status) {
    case "ready": return [btn("Diff", "diff"), btn("Accept", "accept", "go")];
    case "finished": return [btn("Close", "accept", "go")];
    case "stopped": return [btn("Resume", "resume", "primary")];
    default: return [];
  }
}

function answerOf(r) {
  if (asksFor(r)) return replyEl(r);
  const p = readsPrompt(r) && inbox.prompts.get(keyOfTask(r));
  if (!p || !p.card) return "";
  const pr = p.pressed;
  const said = pr && pr.sending ? `Pressing ${pr.key} in its pane…` : pr && pr.sent ? `Pressed ${pr.key} in its pane.` : "";
  const opts = (p.card.options || []).map((o) => optEl({ "data-inpress": o.key, "data-key": keyOfTask(r), "data-label": o.label,
    disabled: !!pr || !live, "aria-pressed": String(!!pr && pr.key === o.key) }, o.key, o.label));
  const [what, ...rest] = p.card.asked || [];
  return [askedBand(what, rest), h("div", { class: "opts" }, opts,
    said ? h("span", { class: "said" }, said, pr.instead ? [" ", h("a", { href: hashOf(r.repo, r.id, "worker") }, "Tell it what to do instead")] : "") : "")];
}

function replyEl(r) {
  const k = keyOfTask(r);
  const sent = sends.filter((s) => s.agent === k && asked(s, r)).map((s) => sendEl(s));
  return h("div", { class: "answer" }, sent,
    h("form", { class: "reply", "data-reply": k },
      h("input", { type: "text", name: "answer", value: act.drafts[k] || "", placeholder: `Your answer, for ${r.coordinator || "the coordinator"}`,
        "aria-label": `Your answer to ${r.id}'s question, for its coordinator`, autocomplete: "off" }),
      h("button", { class: "btn primary send", type: "submit", "aria-label": "Send", title: "Send" }, svg(ICON.up))));
}

const rowByKey = (k) => rows.find((r) => keyOfTask(r) === k);

document.addEventListener("click", (e) => {
  const b = e.target.closest("[data-ib]");
  if (b) {
    const r = rowByKey(b.dataset.key);
    if (b.disabled || !r) return;
    if (b.dataset.ib === "diff") return openDrawer("diff", r);
    if (b.dataset.ib === "accept") {
      const ask = asksOn(r).find((a) => !a.void && ownAnswer(r, a));
      askFirst("accept", r, { at: "inbox", ...(ask ? { ask: ask.id } : {}) });
      return drawConfirm();
    }
    return void run(b.dataset.ib, undefined, aimOf(r));
  }
  const opt = e.target.closest("[data-inpress]");
  if (opt) {
    const r = rowByKey(opt.dataset.key);
    return void (opt.disabled || !r || pressIn(r, opt.dataset.inpress, opt.dataset.label));
  }
  const row = e.target.closest(".ib");
  if (row && !e.target.closest("a, button, input, form, .msg")) location.hash = row.dataset.open;
});
