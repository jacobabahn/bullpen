// The cards that ask, at the chat's end: a permission prompt (the `prompt` event's), an
// AskUserQuestion, a coordinator's `bullpen ask`.
"use strict";

const textOf = (i) => (i.parts ? i.parts.map((p) => (p.pasted != null ? p.pasted : p.text)).join("") : i.text || "").replace(/\s+/g, " ").trim();
const same = (a, b) => String(a || "").replace(/^●\s*/, "").trim() === String(b || "").replace(/^●\s*/, "").trim();
const CARD_IC = {
  term: '<svg class="ic" width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M3 4.5l3 3-3 3M8 11.5h5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  warn: '<svg class="ic" width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.3l6.1 10.9H1.9z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M8 6.6v2.9" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="8" cy="11.3" r=".9" fill="currentColor"/></svg>',
};

/** Is the lane's chat an Antigravity agent's? */
const onAgy = (L) => !!(L.chat && L.chat.agent && L.chat.agent.agy);
const onOpenCode = (L) => !!(L.chat && L.chat.agent && L.chat.agent.opencode);

/** The AskUserQuestion still waiting on an answer, if the lane's chat ends with one. */
function pendingQuestion(L) {
  const items = L.chat && L.chat.items;
  if (!items) return null;
  for (let i = items.length - 1; i >= 0; i--) {
    const it = items[i];
    if (it.kind === "question") return it.answers || it.error ? null : it;
  }
  return null;
}

/** Is the prompt on the screen the pending question's (one of its questions, or its review)? */
function forQuestion(L, p) {
  const q = pendingQuestion(L);
  return !!(q && p && (p.review || (q.questions || []).some((x) => same(x.question, p.question))));
}

/** Does this row's task have a coordinator's question to answer? */
const asksFor = (r) => !!r && r.kind === "task" && r.status === "needs" && !!r.task.ask;

function actCards(L) {
  const sel = L.sel, out = [], r = rowFor(sel);
  if (asksFor(r)) out.push(askCard(L, r));
  if (isChief(sel)) out.push(...chief.asks.map(chiefAskCard));
  const p = L.prompt;
  if (p && !forQuestion(L, p)) {
    const who = whoOf(sel);
    if (p.who === who) out.push(promptCard(L, p));
    else out.push(h("div", { class: "warnline" }, `Its ${p.who} is at a prompt: `, h("a", { href: hashOf(sel.repo, sel.id, p.who) }, `answer it in the ${p.who}'s chat`)));
  }
  return comes(L, out);
}

function comes(L, cards) {
  const was = L.came || new Set(), keys = cards.map((el) => `${el.getAttribute("aria-label")} ${el.dataset.m || ""} ${el.dataset.card || ""}`);
  cards.forEach((el, i) => { if (el.matches(".card") && !was.has(keys[i])) el.classList.add("in"); });
  L.came = new Set(keys);
  return cards;
}

function cardHead(state, who, words, step, ...end) {
  return h("div", { class: "card-h" }, state === "ready" ? mark("ready") : h("span", { class: state ? `card-dot ${state}` : "card-dot" }),
    h("span", { class: "card-t" }, h("span", { class: "card-who" }, who), words, typeof step === "string" && step ? h("span", { class: "card-step" }, step) : step || ""), ...end);
}

const termLink = (sel, title = "Show its terminal") => h("a", { class: "card-term", href: hashOf(sel.repo, sel.id, sel.who, "term"), "data-view": "term",
  title, "aria-label": "Show its terminal" }, svg(CARD_IC.term));

const optEl = (attrs, key, label, desc) => h("button", { class: /^No\b/.test(label) ? "opt no" : "opt", type: "button", ...attrs },
  h("span", { class: "k" }, key), h("span", { class: "l" }, label, desc ? h("small", {}, desc) : ""));

function optButton(L, p, key, label, desc, enabled) {
  const pr = L.pressed[p.id], on = !!pr && pr.key === key;
  return optEl({ "data-press": key, "data-prompt": p.id, "data-label": label, disabled: !enabled || !!(pr && (pr.sending || pr.sent)), "aria-pressed": String(on) },
    on && pr.sending ? mark("working") : on && pr.sent ? mark("ready") : key, label, desc);
}

function chooseButton(L, p, key, label, desc, enabled) {
  const pr = L.pressed[p.id];
  return optEl({ "data-choose": key, "data-prompt": p.id, disabled: !enabled || !!(pr && (pr.sending || pr.sent)), "aria-pressed": String(chosenKeys(L, p).includes(key)) },
    key, label, desc);
}

function chosenKeys(L, p) {
  const on = L.chosen[p.id] || p.checked || [];
  return (p.options || []).map((o) => o.key).filter((k) => on.includes(k));
}

function chooseOpt(L, key, pid) {
  const p = L.prompt;
  if (!p || p.id !== pid) return;
  const was = chosenKeys(L, p);
  L.chosen[pid] = was.includes(key) ? was.filter((k) => k !== key) : [...was, key];
  drawItems(L, false);
}

function pressedLine(L, p) {
  const pr = L.pressed[p.id];
  if (pr && pr.sending) return `Pressing ${pr.key} in its pane…`;
  if (pr && pr.sent) return `Pressed ${pr.key} in its pane: the chat goes on when it does.`;
  return "";
}

function askedBand(what, lines) {
  const warns = lines.filter((l) => /^⚠/.test(l)).map((l) => l.replace(/^⚠\s*/, ""));
  const rest = lines.filter((l) => !/^⚠/.test(l)), bash = /^Bash command$/i.test(what || "");
  const desc = bash && rest.length > 1 ? rest.pop() : "";
  if (!rest.length && !warns.length) return "";
  return h("div", { class: "card-run" },
    rest.length ? h("div", { class: bash ? "card-cmd bash" : "card-cmd" }, bash ? h("span", { class: "ps", "aria-hidden": "true" }, "$") : "",
      h("code", {}, rest.join("\n")), desc ? h("span", { class: "card-desc" }, desc) : "") : "",
    warns.map((w) => h("div", { class: "card-warn" }, svg(CARD_IC.warn), h("span", {}, w))));
}

/** A permission prompt (or a coordinator's own), read from its pane's screen. */
function promptCard(L, p) {
  const sel = L.sel, [what, ...rest] = p.asked || [], said = pressedLine(L, p);
  return h("section", { class: "card msg", "aria-label": `${sel.id} needs your answer`, "data-card": p.id },
    cardHead("", sel.id, " needs your answer", what || "", termLink(sel)),
    L.refused ? h("p", { class: "bad" }, `${L.refused}. This is the prompt there now.`) : "",
    askedBand(what, rest),
    h("div", { class: "q" }, p.question || ""),
    h("div", { class: "opts" }, (p.options || []).map((o) => optButton(L, p, o.key, o.label, "", true))),
    h("div", { class: "card-f" }, said ? h("span", {}, said) : h("span", { class: "idle" }, "Its option is pressed in its pane, as the board's i presses it.")));
}

/** An AskUserQuestion (or ask_question), from the transcript: the question its pane's screen shows, with its
 * options to press (single choice; Antigravity's several to check, then Submit; Claude Code's several and
 * typing an answer stay in its pane), then the screen's own "Review your answers"; answered, a line a question. */
function questionItem(item, L) {
  const sel = L.sel;
  const qs = Array.isArray(item.questions) ? item.questions : [];
  const answers = item.answers && typeof item.answers === "object" ? item.answers : null;
  const done = !!(answers || item.error);
  const live = !done && item === pendingQuestion(L) && forQuestion(L, L.prompt) ? L.prompt : null;
  const now = live && !live.review ? qs.findIndex((q) => same(q.question, live.question)) : -1;
  const several = now >= 0 && (onAgy(L) || onOpenCode(L)) && !!live.several;
  const name = (q, j) => q.header || `Question ${j + 1}`;
  const body = [];
  if (item.error) body.push(h("p", { class: "bad" }, item.error));
  if (L.refused && live) body.push(h("p", { class: "bad" }, `${L.refused}. The card shows what's there now.`));
  if (done || (live && live.review)) {
    body.push(h("div", { class: "card-done" }, qs.map((q, j) => {
      const said = answers ? String(answers[q.question] ?? "") : "";
      return h("div", {}, h("span", {}, name(q, j)), said ? h("b", {}, said) : h("span", {}, q.question || ""));
    })));
  } else {
    if (now > 0) body.push(h("div", { class: "card-done" }, qs.slice(0, now).map((q, j) => h("div", {}, h("span", {}, name(q, j)), h("span", {}, "Answered in its pane")))));
    qs.forEach((q, j) => {
      if (now >= 0 && j !== now) return;
      if (now < 0 && qs.length > 1) body.push(h("div", { class: "q-h" }, name(q, j)));
      body.push(h("div", { class: "q" }, q.question || ""));
      const here = j === now && !q.multiSelect && !several, checks = j === now && several;
      body.push(h("div", { class: "opts" }, (q.options || []).map((o, i) => {
        const label = typeof o === "string" ? o : o.label || "", key = String(i + 1);
        const shown = !!live && (live.options || []).some((x) => x.key === key && same(x.label, label));
        if (checks) return chooseButton(L, live, key, label, o.description, shown);
        if (!here) return optEl({ disabled: true, "aria-pressed": "false" }, key, label, o.description);
        return optButton(L, live, key, label, o.description, shown);
      })));
      if (j === now && q.multiSelect && !several) body.push(h("p", { class: "card-said" }, "Several can be chosen here: answer this one in its pane."));
    });
  }
  let foot = "";
  if (live && live.review) {
    const busy = !!(L.pressed[live.id] && (L.pressed[live.id].sending || L.pressed[live.id].sent));
    foot = h("div", { class: "card-f review" }, (live.options || []).map((o) => h("button", { class: o.key === "1" ? "btn primary" : "btn ghost", type: "button",
      "data-press": o.key, "data-prompt": live.id, "data-label": o.label, disabled: busy }, o.label)), h("span", {}, pressedLine(L, live) || "As its pane asks"));
  } else if (several) {
    const pr = L.pressed[live.id], keys = chosenKeys(L, live);
    const labels = keys.map((k) => (live.options.find((o) => o.key === k) || {}).label).join(", ");
    foot = h("div", { class: "card-f review" }, h("button", { class: "btn primary", type: "button", "data-press": keys.join(","), "data-prompt": live.id,
      "data-label": labels, disabled: !keys.length || !!(pr && (pr.sending || pr.sent)) }, "Submit"),
    h("span", {}, pressedLine(L, live) || (keys.length ? "Those checked here are checked in its pane, then submitted." : "Check one or more, then Submit.")));
  } else if (!done) {
    const words = live ? pressedLine(L, live) || "Each option is pressed in its pane. To type an answer of your own, use its pane."
      : item === pendingQuestion(L) && !L.prompt ? "Waiting for its pane to show the question…" : "Its pane doesn't show this question now: answer it there.";
    foot = h("div", { class: "card-f" }, h("span", {}, words));
  }
  const step = live && live.review ? "Review your answers" : now >= 0 ? `${qs.length > 1 ? `${now + 1} of ${qs.length} · ` : ""}${name(qs[now], now)}`
    : qs.length > 1 ? `${qs.length} questions` : qs.length ? name(qs[0], 0) : "";
  const src = onAgy(L) ? "ask_question, from the transcript" : onOpenCode(L) ? "question, from its session" : "AskUserQuestion, from the transcript";
  return h("section", { class: done ? "card msg answered" : "card msg", "aria-label": `${sel.id} asks` },
    cardHead(done ? "ready" : "", sel.id, done ? " asked" : " asks", h("span", { class: "card-step", title: src }, step),
      done ? "" : termLink(sel, "Answer in its pane instead")), body, foot);
}

/** Press a prompt's option in the lane's agent's pane: refused when the prompt changed meanwhile. */
async function press(L, key, pid, label) {
  const sel = L.sel;
  if (!sel || !pid) return;
  const went = L.went;
  L.pressed[pid] = { key, sending: true };
  drawItems(L, false);
  drawKeys(L);
  const out = await post(actUrl(sel, "answer"), { key, prompt: pid });
  L.pressed[pid] = out.ok ? { key, sent: true } : {};
  const why = out.ok ? "" : (out.error || "It wasn't pressed").replace(/[.:]?\s*nothing was sent$/, "");
  if (went === L.went) L.refused = why;
  else if (why) toast(out.error || why, true); // its prompt has gone: not the next one's to say
  if (out.ok && /^No, and tell/i.test(label || "") && L.sel && keyOf(L.sel) === keyOf(sel)) {
    L.instead = true;
    drawDockAgain(L);
  }
  drawItems(L, false);
  drawKeys(L);
}

/** The coordinator's question about a task (`bullpen ask`): answered with `reply`. */
function askCard(L, r) {
  const k = keyOfTask(L.sel), co = r.coordinator || "the coordinator";
  const from = r.coordinator ? `${r.coordinator}, the coordinator,` : "Its coordinator";
  return h("section", { class: "card msg", "aria-label": `${from} asks about ${r.id}` },
    cardHead("", r.coordinator || "Its coordinator", ` asks about ${r.id}`, ""),
    h("p", { class: "card-ask" }, r.task.why || ""),
    replyEls(L, r),
    h("form", { class: "reply", "data-reply": k },
      h("input", { type: "text", name: "answer", value: act.drafts[k] || "", placeholder: `Answer ${co}`,
        "aria-label": "Your answer, for the coordinator", autocomplete: "off" }),
      h("button", { class: "btn primary icon-btn", type: "submit", title: "Send", "aria-label": "Send" }, svg(ICON.up))),
    h("p", { class: "card-note" }, `Goes to ${co}, not to ${r.id}'s worker.`));
}

function sendReply(form) {
  const shown = laneOf(form).sel, r = rows.find((x) => x.kind === "task" && keyOfTask(x) === form.dataset.reply);
  const sel = shown && isSel(r || {}, shown) ? shown : r && { ...aimOf(r), who: "worker" };
  const input = form.querySelector("input"), raw = input.value;
  if (!sel || !r || !raw.trim()) return;
  delete act.drafts[form.dataset.reply];
  input.value = "";
  sendFrom(sel, "reply", raw, r.task.why || "");
}

/** Keep what has focus in the bubbles and the cards (a reply line, a bubble's button, Send now, an option
 * checked or unchecked) across a redraw; a button that went leaves it on its bubble. */
function keepFocus(box) {
  const el = document.activeElement;
  const checked = el && box.contains(el) && el.closest("[data-choose]");
  if (checked) {
    return () => {
      const again = box.querySelector(`[data-choose="${CSS.escape(checked.dataset.choose)}"][data-prompt="${CSS.escape(checked.dataset.prompt)}"]`);
      if (again) again.focus({ preventScroll: true });
    };
  }
  const sent = el && box.contains(el) && el.closest("[data-send]");
  if (sent) {
    return () => {
      const again = box.querySelector(`[data-send="${sent.dataset.send}"]`);
      const to = again && ((el.dataset.again && again.querySelector(`[data-again="${el.dataset.again}"]`)) || again);
      if (to) to.focus({ preventScroll: true });
    };
  }
  const queued = el && box.contains(el) && el.closest("[data-queued]");
  if (queued) {
    return () => {
      const again = box.querySelector(`[data-queued="${CSS.escape(queued.dataset.queued)}"]`);
      const to = again && ((el.dataset.now && again.querySelector("[data-now]:enabled")) || again);
      if (to) to.focus({ preventScroll: true });
    };
  }
  const form = el && box.contains(el) && el.closest("[data-reply]");
  if (!form) return () => {};
  const at = [el.selectionStart, el.selectionEnd];
  return () => {
    const again = box.querySelector(`[data-reply="${CSS.escape(form.dataset.reply)}"] input`);
    if (again) {
      again.focus();
      again.setSelectionRange(at[0], at[1]);
    }
  };
}
