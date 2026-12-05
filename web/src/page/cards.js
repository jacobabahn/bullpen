// The cards that ask, at the chat's end: a permission prompt (the `prompt` event's), an
// AskUserQuestion, a coordinator's `bullpen ask`.
"use strict";

const textOf = (i) => (i.parts ? i.parts.map((p) => (p.pasted != null ? p.pasted : p.text)).join("") : i.text || "").replace(/\s+/g, " ").trim();
const same = (a, b) => String(a || "").replace(/^●\s*/, "").trim() === String(b || "").replace(/^●\s*/, "").trim();

/** Is the lane's chat an Antigravity agent's? */
const onAgy = (L) => !!(L.chat && L.chat.agent && L.chat.agent.agy);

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
  return out;
}

function optButton(L, p, key, label, desc, enabled) {
  const pr = L.pressed[p.id];
  return h("button", { class: "opt", type: "button", "data-press": key, "data-prompt": p.id, "data-label": label,
    disabled: !enabled || !!(pr && (pr.sending || pr.sent)), "aria-pressed": String(!!pr && pr.key === key) },
    h("span", { class: "kbd" }, key), h("span", {}, label, desc ? h("small", {}, desc) : ""));
}

function pressedLine(L, p) {
  const pr = L.pressed[p.id];
  if (pr && pr.sending) return `Pressing ${pr.key} in its pane…`;
  if (pr && pr.sent) return `Pressed ${pr.key} in its pane: the chat goes on when it does.`;
  return "";
}

/** A permission prompt (or a coordinator's own), read from its pane's screen. */
function promptCard(L, p) {
  const sel = L.sel, [what, ...rest] = p.asked || [];
  return h("section", { class: "card msg", "aria-label": `${sel.id} needs your answer` },
    h("div", { class: "card-h" }, mark("needs"), h("span", {}, `${sel.id} needs your answer`), h("span", { class: "src" }, "Read from its pane")),
    h("div", { class: "card-b" },
      L.refused ? h("p", { class: "bad" }, `${L.refused}. This is the prompt there now.`) : "",
      h("div", { class: "q" }, p.question || ""),
      what ? h("div", { class: "asked-h" }, what) : "",
      rest.length ? h("pre", { class: "asked" }, rest.join("\n")) : "",
      h("div", { class: "opts" }, (p.options || []).map((o) => optButton(L, p, o.key, o.label, "", true)))),
    h("div", { class: "card-f" }, pressedLine(L, p) ? h("span", {}, pressedLine(L, p)) : h("span", { class: "idle" }, "Its option is pressed in its pane, as the board's i presses it."),
      h("span", { class: "sp" }), h("a", { href: hashOf(sel.repo, sel.id, sel.who, "term"), "data-view": "term" }, "Show terminal")));
}

/** An AskUserQuestion, from the transcript: each question with its options and their
 * descriptions. Answered on its pane's screen, a question at a time: the one the
 * screen shows has its options to press (single choice; multiple choice and typing an
 * answer stay in its pane), then the screen's own "Review your answers" step. */
function questionItem(item, L) {
  const sel = L.sel;
  const qs = Array.isArray(item.questions) ? item.questions : [];
  const answers = item.answers && typeof item.answers === "object" ? item.answers : null;
  const done = !!(answers || item.error);
  const live = !done && item === pendingQuestion(L) && forQuestion(L, L.prompt) ? L.prompt : null;
  const now = live && !live.review ? qs.findIndex((q) => same(q.question, live.question)) : -1;
  const body = [];
  if (item.error) body.push(h("p", { class: "bad" }, item.error));
  if (L.refused && live) body.push(h("p", { class: "bad" }, `${L.refused}. The card shows what's there now.`));
  if (qs.length > 1) {
    body.push(h("div", { class: "qtabs" }, qs.map((q, j) => h("span", {
      class: `qtab ${j === now ? "now" : (now > j || (live && live.review)) ? "done" : ""}` }, q.header || `Question ${j + 1}`))));
  }
  qs.forEach((q, j) => {
    const chosen = answers ? String(answers[q.question] ?? "") : "";
    if (qs.length === 1 && q.header) body.push(h("div", { class: "qtabs" }, h("span", { class: "qtab" }, q.header)));
    body.push(h("div", { class: j === now ? "q now" : "q" }, q.question || ""));
    const here = j === now && !q.multiSelect;
    const opts = (q.options || []).map((o, i) => {
      const label = typeof o === "string" ? o : o.label || "";
      const key = String(i + 1);
      const onScreen = here && (live.options || []).some((x) => x.key === key && same(x.label, label));
      if (here) return optButton(L, live, key, label, o.description, onScreen);
      const picked = chosen && chosen.split(", ").includes(label);
      return h("button", { class: "opt", type: "button", disabled: true, "aria-pressed": String(!!picked) },
        h("span", { class: "kbd" }, key), h("span", {}, label, o.description ? h("small", {}, o.description) : ""));
    });
    body.push(h("div", { class: "opts" }, opts));
    if (j === now && q.multiSelect) body.push(h("p", { class: "plain dim" }, "Several can be chosen here: answer this one in its pane."));
    if (chosen && !opts.some((o) => o.getAttribute("aria-pressed") === "true")) body.push(h("p", { class: "plain" }, `Answered: ${chosen}`));
  });
  let foot = "";
  if (live && live.review) {
    foot = h("div", { class: "card-f review" }, h("span", {}, "Review your answers, as its pane asks:"), h("span", { class: "sp" }),
      (live.options || []).map((o) => h("button", { class: o.key === "1" ? "btn primary" : "btn", type: "button", "data-press": o.key,
        "data-prompt": live.id, "data-label": o.label, disabled: !!(L.pressed[live.id] && (L.pressed[live.id].sending || L.pressed[live.id].sent)) }, o.label)));
  } else if (!done) {
    const words = live ? pressedLine(L, live) || "Each option is pressed in its pane. To type an answer of your own, use its pane."
      : onAgy(L) && qs.some((q) => q.multiSelect) ? "Several can be chosen here: answer this one in its pane."
      : item === pendingQuestion(L) && !L.prompt ? "Waiting for its pane to show the question…" : "Its pane doesn't show this question now: answer it there.";
    foot = h("div", { class: "card-f" }, h("span", {}, words));
  }
  return h("section", { class: done ? "card msg answered" : "card msg", "aria-label": `${sel.id} asks` },
    h("div", { class: "card-h" }, mark(done ? "ready" : "needs"),
      h("span", {}, done ? `${sel.id} asked` : qs.length > 1 ? `${sel.id} asks ${qs.length} questions` : `${sel.id} asks`),
      h("span", { class: "src" }, onAgy(L) ? "ask_question, from the transcript" : "AskUserQuestion, from the transcript")),
    h("div", { class: "card-b" }, body), foot);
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
  const k = keyOfTask(L.sel);
  const from = r.coordinator ? `${r.coordinator}, the coordinator,` : "Its coordinator";
  return h("section", { class: "card msg", "aria-label": `${from} asks about ${r.id}` },
    h("div", { class: "card-h" }, mark("needs"), h("span", {}, `${from} asks about ${r.id}`), h("span", { class: "src" }, "bullpen ask")),
    h("div", { class: "card-b" }, h("div", { class: "q" }, r.task.why || ""),
      replyEls(L, r),
      h("form", { class: "reply", "data-reply": k },
        h("input", { type: "text", name: "answer", value: act.drafts[k] || "", placeholder: "Your answer, for the coordinator",
          "aria-label": "Your answer, for the coordinator", autocomplete: "off" }),
        h("button", { class: "btn primary", type: "submit" }, "Send"))),
    h("div", { class: "card-f" }, h("span", {}, "It goes to the coordinator, as the board's i sends it, not to the worker.")));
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

/** Keep what has focus in the bubbles and the cards (a reply line, a bubble's button, Send now) across a
 * redraw; a button that went leaves it on its bubble. */
function keepFocus(box) {
  const el = document.activeElement;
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
