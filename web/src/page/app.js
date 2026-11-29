// bullpen web's page (docs/prd/web.md): the sidebar from /api/fleet and its `fleet`
// events, ⌘K to jump, and the chat the hash names (#repo/BP-3, #repo/BP-3/reviewer,
// #repo/c1) from /api/chat and `chat` events, or with /term at the end the pane's
// screen (>_) from `screen` events. It draws what the server sends and
// decides nothing worth a test: the groups, the board's words and the chat items are
// the server's. What an agent said and a screen's lines come as HTML the server
// escaped and go in as they are; everything else goes in as text. Acting from the page
// (its own block below: the composer, the prompt cards, the header's actions, their
// confirms and the drawers) posts to the server, which runs the board's bullpen command
// for each.
"use strict";

(function () {
  const $ = (id) => document.getElementById(id);

  // ---------- state ----------
  let fleet = null; // the latest snapshot
  let rows = []; // the sidebar's rows, in their groups' order
  let live = false; // the event stream is open
  let stream = null;
  let retry; // the timer that opens a refused stream again
  let shown; // the key of what's shown (keyOf), once something is
  let shownView; // and its view: "chat" or "term"
  let chat = null; // the chat shown: {key, state, items, more, source, agent, error}
  let pending = []; // chat events heard before the chat's first read came
  const opened = new Set(); // the tool lines opened, by item ID
  const pal = { on: false, q: "", i: 0 };

  // ---------- small helpers ----------
  /** An element: h("div", {class: "x"}, child, "text", …); text is always text. */
  function h(tag, attrs, ...kids) {
    const el = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (v === false || v == null) continue;
      if (k === "class") el.className = v;
      else el.setAttribute(k, v === true ? "" : v);
    }
    for (const k of kids.flat()) {
      if (k == null || k === false) continue;
      el.append(k instanceof Node ? k : document.createTextNode(String(k)));
    }
    return el;
  }

  /** Our own SVG (never data) as an element. */
  function svg(markup) {
    const t = document.createElement("template");
    t.innerHTML = markup.trim();
    return t.content.firstChild;
  }

  const ICON = {
    chev: '<svg class="chev" width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M3.5 2l3 3-3 3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    up: '<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 13V3.5M3.8 7.5L8 3.3l4.2 4.2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    back: '<svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d="M12.5 4l-6 6 6 6" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    doc: '<svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 1.8h5.2L12.5 5v9.2H4z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/></svg>',
  };

  // The board's marks, drawn: a task's by its status, a coordinator's by its word.
  const RING = (cls) => `<circle cx="8" cy="8" r="5" class="${cls}" stroke-width="2"/>`;
  const ARC = (cls, d) => `<g class="spin"><path d="${d}" class="${cls}" stroke-width="2" stroke-linecap="round"/></g>`;
  const MARKS = {
    needs: '<circle cx="8" cy="8" r="5" class="f-amber"/>',
    stopped: '<rect x="3" y="3" width="10" height="10" rx="2.5" class="f-red"/>',
    triage: '<circle cx="8" cy="8" r="5.2" class="s-ink2" stroke-width="1.5"/><circle cx="8" cy="8" r="2.2" class="s-ink2" stroke-width="1.5"/>',
    ready: '<path d="M3.5 8.4l3 3 6-6.6" class="s-green" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>',
    finished: '<path d="M8 2.5l5.5 5.5L8 13.5 2.5 8z" class="f-green"/>',
    review: RING("s-blue-fill") + ARC("s-blue", "M8 3a5 5 0 0 1 5 5"),
    working: RING("s-line2") + ARC("s-ink2", "M8 3a5 5 0 0 1 4.3 2.5"),
    todo: '<circle cx="8" cy="8" r="5" class="s-ink3" stroke-width="1.6" stroke-dasharray="1.6 2.3"/>',
    done: '<circle cx="8" cy="8" r="2.2" class="f-ink3"/>',
    dropped: '<path d="M4.5 8h7" class="s-ink3" stroke-width="1.8" stroke-linecap="round"/>',
    "c-working": RING("s-line2") + ARC("s-ink2", "M8 3a5 5 0 0 1 4.3 2.5"),
    "c-idle": '<circle cx="8" cy="8" r="5" class="s-ink3" stroke-width="1.6"/>',
    "c-blocked": '<circle cx="8" cy="8" r="5" class="f-amber"/>',
    "c-unknown": '<circle cx="8" cy="8" r="5" class="s-ink3" stroke-width="1.6" stroke-dasharray="1.6 2.3"/>', // the board's: todo's dotted ring
    "c-gone": '<path d="M4.5 4.5l7 7M11.5 4.5l-7 7" class="s-amber" stroke-width="2" stroke-linecap="round"/>',
  };
  function mark(kind) {
    const body = MARKS[kind] || MARKS.done;
    return svg(`<svg class="m" viewBox="0 0 16 16" aria-hidden="true">${body}</svg>`);
  }

  const STATUS = {
    needs: "Needs you", stopped: "Stopped", triage: "Coordinator on it", ready: "Ready to accept",
    finished: "Finished", review: "In review", working: "Working", todo: "Queued", done: "Done", dropped: "Dropped",
  };
  const COORD = { working: "Working", idle: "Idle", blocked: "Blocked at a prompt", gone: "Gone", unknown: "Not known" };
  const upper = (s) => (s ? s[0].toUpperCase() + s.slice(1) : s);

  /** "now", "6m", "2h", "1d", as the board says an age. */
  function ago(ms) {
    if (!ms) return "";
    const s = Math.max(0, (Date.now() - ms) / 1000);
    for (const [u, n] of [["d", 86400], ["h", 3600], ["m", 60]]) if (s >= n) return Math.floor(s / n) + u;
    return "now";
  }
  /** A length of time as the chat's items say it: "26 s", "4 min 38 s", "1 h 29 min". */
  function span(ms) {
    const t = Math.floor((ms || 0) / 1000), hr = Math.floor(t / 3600), m = Math.floor(t / 60) % 60, s = t % 60;
    if (!hr && !m) return `${s} s`;
    if (!hr) return m < 10 && s ? `${m} min ${s} s` : `${m} min`;
    return m ? `${hr} h ${m} min` : `${hr} h`;
  }
  function clock(at) {
    const d = new Date(at);
    if (isNaN(d)) return "";
    const t = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    return d.toDateString() === new Date().toDateString() ? t : `${d.toLocaleDateString([], { day: "numeric", month: "short" })}, ${t}`;
  }
  const stamp = (s) => (s ? Date.parse(s) || 0 : 0);

  // ---------- where we are: the hash ----------
  /** {repo, id, who, view} from #repo/ID[/reviewer][/term], or null. */
  function route() {
    const parts = location.hash.slice(1).split("/").filter(Boolean).map(decodeURIComponent);
    if (parts.length < 2) return null;
    const view = parts.length > 2 && parts[parts.length - 1] === "term" ? "term" : "chat";
    return { repo: parts[0], id: parts[1], who: parts[2] === "reviewer" ? "reviewer" : "worker", view };
  }
  function hashOf(repo, id, who, view) {
    return "#" + [repo, id].map(encodeURIComponent).join("/") + (who === "reviewer" ? "/reviewer" : "") + (view === "term" ? "/term" : "");
  }
  const keyOf = (r) => r && `${r.repo}/${r.id}/${r.who}`;

  // ---------- the sidebar ----------
  const NEEDS_ORDER = { needs: 0, stopped: 0, ready: 1, finished: 2 };
  const ACTIVE_ORDER = { review: 0, working: 1, triage: 2, todo: 3 };

  function taskRow(repo, t) {
    const task = t.task || {};
    const st = task.status || "";
    const since = stamp(task.since || task.updated);
    const awaits = st === "ready" || st === "finished";
    return {
      kind: "task", repo: repo.name, id: task.id, group: t.group, status: st, mark: st, task,
      title: task.title || "", line: t.words || "", since,
      overdue: st === "needs" && since && Date.now() - since > 5 * 60 * 1000,
      risk: awaits && task.risk && task.risk.level,
      coordinator: task.coordinator, confirm: t.confirm,
    };
  }
  function coordRow(repo, c) {
    const word = c.word || "idle";
    return {
      kind: "coordinator", repo: repo.name, id: c.id, group: c.group, status: word, mark: "c-" + word, coord: c,
      title: `${repo.name}'s coordinator`, line: COORD[word] + (c.text ? `: ${c.text}` : ""),
      since: c.at ? c.at * 1000 : 0,
    };
  }

  /** The rows in their groups, across repositories: Needs you longest-waiting first (tasks
   * that need you, then ready, finished, then blocked coordinators); Active a repository
   * at a time, its coordinators then its tasks (in review, working, the coordinator's,
   * queued); Done newest first. */
  function rowsOf(f) {
    const needs = [], active = [], done = [];
    (f.repos || []).forEach((repo, ri) => {
      for (const c of repo.coordinators || []) {
        const r = coordRow(repo, c);
        (r.group === "needs" ? needs : active).push([r, ri, -1]);
      }
      (repo.tasks || []).forEach((t, ti) => {
        const r = taskRow(repo, t);
        ({ needs, done }[r.group] || active).push([r, ri, ti]);
      });
    });
    const rank = (r, order) => (r.kind === "coordinator" ? (order === NEEDS_ORDER ? 3 : -1) : order[r.status] ?? 4);
    needs.sort((a, b) => rank(a[0], NEEDS_ORDER) - rank(b[0], NEEDS_ORDER) || (a[0].since || Infinity) - (b[0].since || Infinity));
    active.sort((a, b) => a[1] - b[1] || rank(a[0], ACTIVE_ORDER) - rank(b[0], ACTIVE_ORDER) || a[2] - b[2]);
    done.sort((a, b) => b[0].since - a[0].since);
    return [...needs, ...active, ...done].map((x) => x[0]);
  }

  const GROUPS = [["needs", "Needs you"], ["active", "Active"], ["done", "Done today and yesterday"]];

  function drawSide() {
    const sel = route();
    const box = $("groups");
    const top = box.scrollTop;
    box.replaceChildren();
    if (!fleet) {
      box.append(h("div", { class: "side-note" }, "Reading what bullpen runs…"));
    } else if (fleet.error) {
      box.append(h("div", { class: "side-note bad" }, `bullpen's state can't be read: ${fleet.error}`));
    } else if (!rows.length) {
      box.append(h("div", { class: "side-note" }, "Nothing yet. Run bullpen up in a repository to start its coordinator."));
    }
    for (const [g, name] of GROUPS) {
      const these = rows.filter((r) => r.group === g);
      if (!these.length) continue;
      box.append(h("div", { class: `group-h ${g}` }, h("span", {}, name), h("span", { class: "n" }, these.length)));
      for (const r of these) box.append(sideRow(r, sel));
    }
    box.scrollTop = top;

    const needs = rows.filter((r) => r.group === "needs");
    const wanting = needs.filter((r) => r.kind === "coordinator" || NEEDS_ORDER[r.status] === 0).length;
    const ready = needs.length - wanting;
    $("counts").replaceChildren(
      wanting ? h("span", { class: "chip amber", title: `${wanting} ${wanting === 1 ? "needs" : "need"} you` }, h("span", { class: "dot" }), wanting) : "",
      ready ? h("span", { class: "chip green", title: `${ready} ready or finished` }, `✓ ${ready}`) : "",
    );
    document.title = needs.length ? `${needs.length} ${needs.length === 1 ? "needs" : "need"} you · bullpen` : "bullpen";
    const n = fleet && fleet.repos ? fleet.repos.length : 0;
    $("live").classList.toggle("on", live);
    $("live-words").textContent = live ? `Live · ${n} ${n === 1 ? "repository" : "repositories"}` : "Reconnecting…";
  }

  function isSel(r, sel) {
    return sel && sel.repo === r.repo && sel.id === r.id;
  }

  function sideRow(r, sel) {
    const on = isSel(r, sel);
    const cls = ["row", r.status === "needs" || r.mark === "c-blocked" ? "wash" : "", on ? "sel" : "",
      r.group === "done" ? "dim" : "", r.kind === "coordinator" ? "coord" : ""].filter(Boolean).join(" ");
    const age = ago(r.since);
    return h("a", { class: cls, href: hashOf(r.repo, r.id, on ? sel.who : "worker"), "aria-current": on ? "page" : false },
      h("span", { class: "mk" }, mark(markFor(r))),
      h("span", {},
        h("span", { class: "l1" }, h("span", { class: "id" }, r.id), h("span", { class: "repo" }, r.repo),
          age ? h("span", { class: r.overdue ? "age over" : "age", title: r.overdue ? "Waiting over 5 minutes" : false }, age) : ""),
        h("span", { class: "t" }, r.title),
        h("span", { class: "d" }, h("span", {}, r.line), r.risk ? risk(r.risk, "", r.task.risk.why) : "")));
  }

  function risk(level, suffix, why) {
    return h("span", { class: `risk ${level}`, title: why || false }, h("i"), level + suffix);
  }

  // ---------- the chat: header ----------
  function header(sel, r) {
    const isTask = !r || r.kind === "task";
    const t = (r && r.task) || {};
    const st = r ? r.status : "";
    const hasReview = isTask && t.review && typeof t.review === "object";
    const who = hasReview ? sel.who : "worker";
    const role = !isTask ? "Coordinator" : who === "reviewer" ? "Reviewer" : "Worker";
    const model = who === "reviewer" ? hasReview && t.review.model : t.worker_model || t.model;
    const l3 = [h("span", { class: `status ${statusClass(st)}` }, r ? (isTask ? STATUS[st] || st : COORD[st]) : "Not running now")];
    if (st === "ready" || st === "finished") {
      if (typeof t.pr === "string" && t.pr) l3.push(prLink(t.pr));
      else if (t.local) l3.push(h("span", { class: "wh" }, "Local branch"));
      if (t.diffstat) l3.push(h("span", { class: "wh num" }, t.diffstat));
    }
    if (hasReview) {
      l3.push(h("span", { class: "seg", role: "group", "aria-label": "Whose chat" },
        ["worker", "reviewer"].map((w) => h("a", { href: hashOf(sel.repo, sel.id, w, sel.view), "aria-current": w === who ? "page" : false }, upper(w)))));
    }
    const term = sel.view === "term";
    l3.push(h("span", { class: "seg", role: "group", "aria-label": "View" },
      h("a", { href: hashOf(sel.repo, sel.id, who), "aria-current": term ? false : "page" }, "Chat"),
      h("a", { href: hashOf(sel.repo, sel.id, who, "term"), "aria-current": term ? "page" : false, title: "The pane's screen", "aria-label": "The pane's screen" },
        h("span", { class: "mono" }, ">_"))));
    return h("header", { class: "head" },
      h("a", { class: "back", href: "#", "aria-label": "All coordinators and tasks" }, svg(ICON.back)),
      h("div", { class: "head-main" },
        h("div", { class: "head-l1" }, mark(r ? markFor(r) : "done"), h("span", { class: "id" }, sel.id), h("span", {}, sel.repo),
          h("span", { class: "chip quiet" }, role + (model ? ` · ${upper(model)}` : ""))),
        h("h1", { class: "head-title" }, r ? r.title : sel.id),
        h("div", { class: "head-l3" }, l3)),
      h("div", { class: "actions" }, actions(r, sel)));
  }

  /** A task's pull request (its `pr` is the URL) as a link: "Pull request #16", as the
   * board's pr_short reads the number. */
  function prLink(url) {
    const n = (url.match(/\/pull\/(\d+)/) || [])[1];
    const safe = /^https?:\/\//.test(url);
    return h(safe ? "a" : "span", { class: "wh", href: safe ? url : false, target: safe ? "_blank" : false, rel: safe ? "noreferrer" : false },
      n ? `Pull request #${n}` : "Pull request");
  }

  function statusClass(st) {
    return { needs: "needs", blocked: "needs", stopped: "stopped", ready: "ready", finished: "ready", review: "review" }[st] || "";
  }

  // ---------- the chat: items ----------
  function parts(item) {
    const ps = item.parts || [{ text: item.text || "" }];
    return ps.map((p) => p.pasted != null
      ? h("div", { class: "paste" }, h("span", { class: "ic" }, "TXT"),
        h("span", {}, h("b", {}, `Pasted text, ${p.lines} ${p.lines === 1 ? "line" : "lines"}`), (p.pasted.split("\n")[0] || "").slice(0, 200)))
      : h("span", {}, p.text));
  }

  function newsItem(item, sel) {
    const [first, ...rest] = (item.text || "").split("\n");
    const target = item.task && rows.find((r) => r.kind === "task" && r.repo === sel.repo && r.id === item.task);
    return h("div", { class: "news" },
      h("span", { class: "mk" }, mark(target ? target.mark : "done")),
      h("span", {}, h("span", { class: "from" }, "bullpen"),
        target ? h("a", { href: hashOf(sel.repo, item.task, "worker") }, first) : first,
        rest.length ? h("pre", {}, rest.join("\n")) : ""));
  }

  function toolsItem(item) {
    const open = opened.has(item.id);
    const head = item.doing
      ? [mark("working"), h("span", { class: "run" }, item.doing)]
      : [svg(ICON.chev), h("span", {}, item.summary || "Used tools")];
    return h("div", { class: open ? "tools msg open" : "tools msg", "data-tools": item.id },
      h("button", { type: "button", "aria-expanded": String(open) }, head, item.ms >= 1000 ? h("span", { class: "dur" }, span(item.ms)) : ""),
      h("div", { class: "calls" }, (item.calls || []).map(callLine)));
  }

  const WORDS = new Set(["Agent", "Task", "WebSearch", "Skill", "ToolSearch"]);
  /** Is what a call did in words (an agent's task, Bash's description), not code? A Bash
   * call with a description says it as it is while it runs (items.rs, doing). */
  const words = (c) => WORDS.has(c.name) || (c.name === "Bash" && !!c.what && c.doing === c.what);
  function callLine(c) {
    const st = c.state === "done" ? h("span", { class: "st ok", title: "Done" }, "✓")
      : c.state === "failed" ? h("span", { class: "st bad" }, "failed")
      : h("span", { class: "st", title: "Running" }, "…");
    return h("div", { class: "call" },
      h("div", { class: "top" }, h("span", { class: "tn", title: c.name }, c.name),
        h("span", { class: words(c) ? "lab words" : "lab", title: c.what || false }, c.what || c.doing || ""), st),
      c.error ? h("div", { class: "out err" }, c.error) : "",
      c.tail ? h("div", { class: "out" }, c.tail) : "");
  }

  function saidItem(item) {
    const el = h("div", { class: "msg say" });
    if (typeof item.html === "string") {
      el.innerHTML = item.html; // escaped by the server's markdown.rs
    } else {
      for (const p of (item.text || "").split(/\n{2,}/)) el.append(h("p", { class: "plain" }, p));
    }
    return el;
  }

  function itemEl(item, sel) {
    switch (item.kind) {
      case "brief":
        return h("div", { class: "brief" }, svg(ICON.doc),
          h("span", {}, item.file ? "Started from its brief" : "Started by bullpen"),
          item.file ? h("span", { class: "file" }, item.file) : "", h("span", { class: "num" }, clock(item.at)));
      case "you":
        return h("div", { class: "msg me" }, h("div", {}, h("div", { class: "bubble" }, parts(item)), h("div", { class: "meta num" }, clock(item.at))));
      case "coordinator": {
        const r = rows.find((x) => x.kind === "task" && x.repo === sel.repo && x.id === sel.id);
        const from = r && r.coordinator ? `${r.coordinator}, the coordinator` : "The coordinator";
        return h("div", { class: "msg me coord" }, h("div", {},
          h("div", { class: "bubble" }, h("span", { class: "who" }, from), parts(item)), h("div", { class: "meta num" }, clock(item.at))));
      }
      case "queued":
        return h("div", { class: "msg me queued" }, h("div", {}, h("div", { class: "bubble" }, item.text), h("div", { class: "meta" }, "Waiting for its turn")));
      case "news": return newsItem(item, sel);
      case "said": return saidItem(item);
      case "tools": return toolsItem(item);
      case "question": return questionItem(item, sel);
      case "worked": case "compacted": case "interrupted":
        return h("div", { class: "sysline" }, item.text || "");
      case "error": return h("div", { class: "errline" }, item.text || "");
      default: return null; // a kind this page doesn't know yet
    }
  }

  // ---------- the chat: drawing ----------
  function rowFor(sel) {
    return sel && rows.find((r) => isSel(r, sel));
  }

  function drawMain() {
    const sel = route();
    $("app").classList.toggle("list", !sel);
    const main = $("main");
    if (!sel) {
      main.replaceChildren(h("div", { class: "scroll" }, h("div", { class: "empty" },
        h("b", {}, "Pick a coordinator or a task"), "⌘K jumps to one by its ID, title or repository; n goes to the next that needs you.")));
      return;
    }
    const isCoord = /^c\d+$/.test(sel.id);
    const head = header(sel, rowFor(sel));
    if (sel.view === "term") {
      main.replaceChildren(head, ...termView(sel, isCoord));
      return void drawScreen();
    }
    const scroll = h("div", { class: "scroll", id: "scroll" }, h("div", { class: "col", id: "col" }));
    main.replaceChildren(head, scroll, dock(sel, isCoord));
    drawItems(true);
  }

  /** Only the header again (the snapshot changed), keeping the chat as it is. */
  function drawHead() {
    const sel = route(), old = document.querySelector(".head");
    if (sel && old) old.replaceWith(header(sel, rowFor(sel)));
  }

  /** The chat's items into its column; at the bottom stays at the bottom. */
  function drawItems(toEnd) {
    const col = $("col"), scroll = $("scroll"), sel = route();
    if (!col || !sel) return;
    const atEnd = toEnd || scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight < 80;
    const kids = [];
    if (!chat || chat.state === "loading") {
      kids.push(h("div", { class: "empty" }, "Reading its chat…"));
    } else if (chat.state === "missing") {
      kids.push(h("div", { class: "empty" }, h("b", {}, "Chat isn't served yet"),
        "This bullpen web doesn't serve chats yet; the sidebar still updates as things change."));
    } else if (chat.state === "error") {
      kids.push(h("div", { class: "empty" }, h("b", {}, "This chat can't be read"), chat.error));
    } else {
      if (chat.more) kids.push(h("button", { class: "btn earlier", type: "button", id: "earlier" }, "Earlier"));
      if (chat.source === "none" || !chat.items.length) {
        kids.push(h("div", { class: "empty" }, h("b", {}, "No chat to show"),
          chat.source === "none" ? "Its Claude Code transcript wasn't found: it may not have started, or it isn't Claude Code." : "Nothing has been said yet."));
      }
      chat.items.forEach((item, i) => {
        const el = itemEl(item, sel);
        if (el) kids.push(el);
        if (i === 0 && chat.source === "title" && !chat.more) {
          kids.push(h("div", { class: "source" }, "Found by its title: it started before bullpen recorded which conversation is whose."));
        }
      });
      kids.push(...actCards(sel));
    }
    const refocus = keepFocus(col);
    col.replaceChildren(...kids);
    refocus();
    if (atEnd) scroll.scrollTop = scroll.scrollHeight;
  }

  // ---------- the chat: reading it ----------
  function chatUrl(sel, before) {
    const q = new URLSearchParams();
    if (!/^c\d+$/.test(sel.id)) q.set("who", sel.who);
    if (before) q.set("before", before);
    return `/api/chat/${encodeURIComponent(sel.repo)}/${encodeURIComponent(sel.id)}?${q}`;
  }

  async function readChat(sel) {
    const key = keyOf(sel);
    chat = { key, state: "loading", items: [] };
    pending = [];
    drawItems(true);
    let res, body;
    try {
      res = await fetch(chatUrl(sel), { headers: { Accept: "application/json" } });
      body = await res.json().catch(() => null);
    } catch (e) {
      if (chat && chat.key === key) {
        Object.assign(chat, { state: "error", error: "The server didn't answer. Is bullpen web still running?" });
        drawItems(true);
      }
      return;
    }
    if (!chat || chat.key !== key) return; // another chat was picked meanwhile
    if (res.status === 404 && !(body && body.error)) chat.state = "missing";
    else if (!res.ok || !body) Object.assign(chat, { state: "error", error: (body && body.error) || `It answered ${res.status}.` });
    else {
      Object.assign(chat, { state: "ok", items: [], more: !!body.more, source: body.source, agent: body.agent, cursor: body.cursor });
      merge(body.items || []);
      for (const p of pending) merge(p);
    }
    pending = [];
    drawItems(true);
  }

  async function readEarlier() {
    const sel = route();
    if (!chat || chat.state !== "ok" || !chat.items.length) return;
    const key = chat.key, scroll = $("scroll"), fromEnd = scroll.scrollHeight - scroll.scrollTop;
    try {
      const res = await fetch(chatUrl(sel, chat.items[0].id), { headers: { Accept: "application/json" } });
      const body = await res.json();
      if (!res.ok || !chat || chat.key !== key) return;
      const have = new Set(chat.items.map((i) => i.id));
      chat.items = [...(body.items || []).filter((i) => !have.has(i.id) && !gone(i)), ...chat.items];
      chat.more = !!body.more;
    } catch (e) {
      return;
    }
    drawItems(false);
    scroll.scrollTop = scroll.scrollHeight - fromEnd;
  }

  const gone = (i) => i.kind === "queued" && i.gone;

  /** Items new or changed, by their ID: a changed one takes its old one's place; a
   * queued one that's gone goes. */
  function merge(items) {
    for (const item of items) {
      const at = chat.items.findIndex((i) => i.id === item.id);
      if (at < 0) {
        if (!gone(item)) chat.items.push(item);
      } else if (gone(item)) chat.items.splice(at, 1);
      else chat.items[at] = item;
    }
  }

  // ---------- the event stream ----------
  /** Open the event stream for what's shown. One that drops reconnects by itself; one
   * the server refused (a 502 while bullpen web restarts) is opened again here. Once
   * back, the chat is read again, for what it missed. */
  function watch(sel, dropped = false) {
    if (stream) stream.close();
    clearTimeout(retry);
    const key = keyOf(sel);
    let w = sel ? `?watch=${encodeURIComponent(sel.repo)}/${encodeURIComponent(sel.id)}${/^c\d+$/.test(sel.id) ? "" : "/" + sel.who}` : "";
    if (sel && sel.view === "term") w += "&screen=1";
    if (sel && chat && chat.key === key && chat.state === "ok" && chat.cursor != null) w += `&cursor=${chat.cursor}`; // what it missed meanwhile
    stream = new EventSource("/events" + w);
    const mine = stream;
    stream.onopen = () => {
      live = true;
      drawSide();
      if (dropped && sel && chat && chat.key === key) readChat(sel);
      dropped = false;
    };
    stream.onerror = () => {
      live = false;
      dropped = true;
      drawSide();
      if (mine.readyState === EventSource.CLOSED && stream === mine) retry = setTimeout(() => watch(route(), true), 3000);
    };
    stream.addEventListener("fleet", (e) => {
      live = true;
      try { setFleet(JSON.parse(e.data)); } catch (err) { /* a bad snapshot: keep the last */ }
    });
    stream.addEventListener("chat", (e) => {
      if (!chat || chat.key !== key) return;
      let data;
      try { data = JSON.parse(e.data); } catch (err) { return; }
      if (data.reset) {
        // the chat drawn again from the start (it moved to another transcript): as /api/chat has it
        Object.assign(chat, { state: "ok", items: [], more: !!data.more, source: data.source, agent: data.agent });
        pending = [];
      } else if (chat.state === "loading") return void pending.push(data.items || []);
      if (chat.state !== "ok") return;
      if (data.cursor != null) chat.cursor = data.cursor;
      merge(data.items || []);
      drawItems(false);
    });
    listenActs(stream, key);
    stream.addEventListener("screen", (e) => heardScreen(key, e.data));
  }

  function setFleet(f) {
    fleet = f;
    rows = rowsOf(f);
    drawSide();
    drawHead();
    actFleet();
    if (pal.on) drawPalette();
  }

  async function readFleet() {
    try {
      const res = await fetch("/api/fleet", { headers: { Accept: "application/json" } });
      if (res.ok && !fleet) setFleet(await res.json());
    } catch (e) { /* the stream brings it */ }
  }

  // ---------- acting from the page (W7) ----------
  // The composer, the prompt cards, the header's actions with their confirms, and the
  // Diff and Tour drawers. Each action posts to the server, which runs the board's
  // bullpen command for it (act.rs): a quick one answers with what it said; a slow one
  // (accept, drop, start, resume, tour) answers at once, its mark spins, and what it
  // said comes as a `done` event. The prompt card is the `prompt` event's.
  const act = {
    prompt: null, // the watched agent's prompt (the `prompt` event's card), or null
    pressed: {}, // prompt ID -> {key, sending, sent}
    refused: "", // why the last press was refused: said with the prompt there then, until it goes
    running: new Map(), // "repo/id" -> the slow action this page started, until its done
    sent: [], // {key, text, at}: sent from here, a faint bubble until its chat has it
    hint: null, // {text, warn}: what the composer's last send said
    instead: false, // "No, and tell Claude…" was pressed: the composer asks what instead
    confirm: null, // {action, force, error}: an accept's or a drop's question, asked first
    drawer: null, // {kind: diff|tour, key, state, data, error, open, steps}
    replied: {}, // "repo/id" -> {sending, sent, error}: a reply to the coordinator's question
    drafts: {}, // "repo/id" -> what's typed in its reply line
    sending: new Set(), // the keys of the chats whose composer's words are on their way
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

  function listenActs(es, key) {
    es.addEventListener("prompt", (e) => {
      if (!chat || chat.key !== key) return;
      let p;
      try { p = JSON.parse(e.data); } catch (err) { return; }
      act.prompt = p && typeof p === "object" ? p : null;
      if (!act.prompt) promptGone();
      drawItems(false);
      drawKeys();
      drawHint();
    });
    es.addEventListener("done", (e) => {
      let d;
      try { d = JSON.parse(e.data); } catch (err) { return; }
      finished(d);
    });
  }

  /** A slow action ended: say what it said; a drop the worktree refused asks to drop anyway. */
  function finished(d) {
    const k = `${d.repo}/${d.task}`;
    if (!act.running.has(k)) return; // another page's
    act.running.delete(k);
    toast(d.ok ? d.said || `${d.task}: done` : `${d.task}: ${d.error}`, !d.ok);
    const sel = route();
    if (sel && keyOfTask(sel) === k) {
      if (d.action === "drop" && d.force) act.confirm = { action: "drop", force: true, error: d.error };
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
    const busy = act.running.get(`${r.repo}/${r.id}`);
    const b = (label, action, cls, title) => h("button", { class: `btn ${cls || ""}`, type: "button", "data-act": action,
      disabled: !!busy, title: title || false }, busy === action ? [mark("working"), DOING[action]] : label);
    const rex = MAC ? b("Open in Rex", "go", "", "bullpen go --switch: the Rex app shows its pane") : "";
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
    if (slow) act.running.set(k, action);
    drawHead();
    drawSide();
    const out = await post(actUrl(sel, action), body);
    if (slow && !out.running) act.running.delete(k);
    if (slow && out.running) setTimeout(() => act.running.get(k) === action && (act.running.delete(k), drawHead(), drawSide()), 5 * 60 * 1000);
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
      act.confirm = { action };
      return drawConfirm();
    }
    if (action === "go") return void run("go", { who: sel.who });
    run(action);
  }

  // ----- the confirm, in the board's words (bullpen_core::confirm, on each task) -----
  function confirmEl() {
    const c = act.confirm, sel = route(), r = sel && rowFor(sel);
    const all = r && r.confirm;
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

  function drawConfirm() {
    if (!act.confirm) return overlay("confirm", null);
    const el = confirmEl(), old = $("confirm");
    if (el && old && el.outerHTML === old.outerHTML) return; // as it is: keep its focus
    overlay("confirm", el);
    if (!el) act.confirm = null; // it isn't ready or open any more
    else el.querySelector("[data-confirm=yes]").focus();
  }

  function confirmed(yes) {
    const c = act.confirm;
    act.confirm = null;
    drawConfirm();
    if (!yes || !c) return;
    if (c.force) run("drop", { force: true });
    else run(c.action);
  }

  // ----- the drawers: Diff and Tour, beside the chat -----
  function openDrawer(kind) {
    const sel = route();
    act.drawer = { kind, key: keyOfTask(sel), state: "loading", open: null, steps: {} };
    drawDrawer();
    if (kind === "diff") readDiff();
    else readTour(true);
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
    overlay("drawer", h("aside", { class: "drawer on", id: "drawer", "aria-label": title },
      h("div", { class: "drawer-h" }, h("span", {}, title), h("span", { class: "sp" }),
        d.kind === "diff" && r && r.task.diffstat ? h("span", { class: "num dim" }, r.task.diffstat) : "",
        h("button", { class: "btn icon-btn ghost", type: "button", "data-close": "drawer", "aria-label": "Close" }, "✕")),
      h("div", { class: "drawer-b" }, body)));
    $("drawer").querySelector(".drawer-b").scrollTop = top;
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

  // ----- what the chat ends with: what was sent, and the cards that ask -----
  const textOf = (i) => (i.parts ? i.parts.map((p) => (p.pasted != null ? p.pasted : p.text)).join("") : i.text || "").replace(/\s+/g, " ").trim();
  const same = (a, b) => String(a || "").replace(/^●\s*/, "").trim() === String(b || "").replace(/^●\s*/, "").trim();

  /** The AskUserQuestion still waiting on an answer, if the chat ends with one. */
  function pendingQuestion() {
    if (!chat || !chat.items) return null;
    for (let i = chat.items.length - 1; i >= 0; i--) {
      const it = chat.items[i];
      if (it.kind === "question") return it.answers || it.error ? null : it;
    }
    return null;
  }

  /** Is the prompt on the screen the pending question's (one of its questions, or its review)? */
  function forQuestion(p) {
    const q = pendingQuestion();
    return !!(q && p && (p.review || (q.questions || []).some((x) => same(x.question, p.question))));
  }

  function actCards(sel) {
    const out = [], k = keyOf(sel);
    act.sent = act.sent.filter((s) => s.key !== k || !chat.items.some((i) => ["you", "queued", "coordinator"].includes(i.kind) && textOf(i) === s.text));
    for (const s of act.sent) {
      if (s.key === k) out.push(h("div", { class: "msg me queued" }, h("div", {}, h("div", { class: "bubble" }, s.text), h("div", { class: "meta" }, "Sent: it shows here once it's taken in"))));
    }
    const r = rowFor(sel);
    if (r && r.kind === "task" && r.status === "needs" && r.task.ask) out.push(askCard(sel, r));
    const p = act.prompt;
    if (p && !forQuestion(p)) {
      const who = isCoordId(sel.id) ? "coordinator" : sel.who;
      if (p.who === who) out.push(promptCard(sel, p));
      else out.push(h("div", { class: "warnline" }, `Its ${p.who} is at a prompt: `, h("a", { href: hashOf(sel.repo, sel.id, p.who) }, `answer it in the ${p.who}'s chat`)));
    }
    return out;
  }

  function optButton(p, key, label, desc, enabled) {
    const pr = act.pressed[p.id];
    return h("button", { class: "opt", type: "button", "data-press": key, "data-prompt": p.id, "data-label": label,
      disabled: !enabled || !!(pr && (pr.sending || pr.sent)), "aria-pressed": String(!!pr && pr.key === key) },
      h("span", { class: "kbd" }, key), h("span", {}, label, desc ? h("small", {}, desc) : ""));
  }

  function pressedLine(p) {
    const pr = act.pressed[p.id];
    if (pr && pr.sending) return `Pressing ${pr.key} in its pane…`;
    if (pr && pr.sent) return `Pressed ${pr.key} in its pane: the chat goes on when it does.`;
    return "";
  }

  /** A permission prompt (or a coordinator's own), read from its pane's screen. */
  function promptCard(sel, p) {
    const [what, ...rest] = p.asked || [];
    return h("section", { class: "card msg", "aria-label": `${sel.id} needs your answer` },
      h("div", { class: "card-h" }, mark("needs"), h("span", {}, `${sel.id} needs your answer`), h("span", { class: "src" }, "Read from its pane")),
      h("div", { class: "card-b" },
        act.refused ? h("p", { class: "bad" }, `${act.refused}. This is the prompt there now.`) : "",
        what ? h("div", { class: "asked-h" }, what) : "",
        rest.length ? h("pre", { class: "asked" }, rest.join("\n")) : "",
        h("div", { class: "q" }, p.question || ""),
        h("div", { class: "opts" }, (p.options || []).map((o) => optButton(p, o.key, o.label, "", true)))),
      h("div", { class: "card-f" }, h("span", {}, pressedLine(p) || "Its option is pressed in its pane, as the board's i presses it.")));
  }

  /** An AskUserQuestion, from the transcript: each question with its options and their
   * descriptions. Answered on its pane's screen, a question at a time: the one the
   * screen shows has its options to press (single choice; multiple choice and typing an
   * answer stay in its pane), then the screen's own "Review your answers" step. */
  function questionItem(item, sel) {
    const qs = Array.isArray(item.questions) ? item.questions : [];
    const answers = item.answers && typeof item.answers === "object" ? item.answers : null;
    const done = !!(answers || item.error);
    const live = !done && item === pendingQuestion() && forQuestion(act.prompt) ? act.prompt : null;
    const now = live && !live.review ? qs.findIndex((q) => same(q.question, live.question)) : -1;
    const body = [];
    if (item.error) body.push(h("p", { class: "bad" }, item.error));
    if (act.refused && live) body.push(h("p", { class: "bad" }, `${act.refused}. The card shows what's there now.`));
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
        if (here) return optButton(live, key, label, o.description, onScreen);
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
          "data-prompt": live.id, "data-label": o.label, disabled: !!(act.pressed[live.id] && (act.pressed[live.id].sending || act.pressed[live.id].sent)) }, o.label)));
    } else if (!done) {
      const words = live ? pressedLine(live) || "Each option is pressed in its pane. To type an answer of your own, use its pane."
        : item === pendingQuestion() && !act.prompt ? "Waiting for its pane to show the question…" : "Its pane doesn't show this question now: answer it there.";
      foot = h("div", { class: "card-f" }, h("span", {}, words));
    }
    return h("section", { class: done ? "card msg answered" : "card msg", "aria-label": `${sel.id} asks` },
      h("div", { class: "card-h" }, mark(done ? "ready" : "needs"),
        h("span", {}, done ? `${sel.id} asked` : qs.length > 1 ? `${sel.id} asks ${qs.length} questions` : `${sel.id} asks`),
        h("span", { class: "src" }, "AskUserQuestion, from the transcript")),
      h("div", { class: "card-b" }, body), foot);
  }

  /** Press a prompt's option in its pane: refused when the prompt changed meanwhile. */
  async function press(key, pid, label) {
    const sel = route();
    if (!sel || !pid) return;
    const went = act.went;
    act.pressed[pid] = { key, sending: true };
    drawItems(false);
    drawKeys();
    const out = await post(actUrl(sel, "answer"), { key, prompt: pid });
    act.pressed[pid] = out.ok ? { key, sent: true } : {};
    const why = out.ok ? "" : (out.error || "It wasn't pressed").replace(/[.:]?\s*nothing was sent$/, "");
    if (went === act.went) act.refused = why;
    else if (why) toast(out.error || why, true); // its prompt has gone: not the next one's to say
    if (out.ok && /^No, and tell/i.test(label || "") && route() && keyOf(route()) === keyOf(sel)) {
      act.instead = true;
      drawDockAgain();
    }
    drawItems(false);
    drawKeys();
  }

  /** The coordinator's question about a task (`bullpen ask`): answered with `reply`. */
  function askCard(sel, r) {
    const k = keyOfTask(sel), st = act.replied[k] || {};
    const from = r.coordinator ? `${r.coordinator}, the coordinator,` : "Its coordinator";
    return h("section", { class: "card msg", "aria-label": `${from} asks about ${r.id}` },
      h("div", { class: "card-h" }, mark("needs"), h("span", {}, `${from} asks about ${r.id}`), h("span", { class: "src" }, "bullpen ask")),
      h("div", { class: "card-b" }, h("div", { class: "q" }, r.task.why || ""),
        st.error ? h("p", { class: "bad" }, st.error) : "",
        st.sent ? h("p", { class: "plain" }, `Sent: ${st.sent}`)
          : h("form", { class: "reply", "data-reply": k },
            h("input", { type: "text", name: "answer", value: act.drafts[k] || "", placeholder: "Your answer, for the coordinator",
              "aria-label": "Your answer, for the coordinator", autocomplete: "off", disabled: !!st.sending }),
            h("button", { class: "btn primary", type: "submit", disabled: !!st.sending }, "Send"))),
      h("div", { class: "card-f" }, h("span", {}, "It goes to the coordinator, as the board's i sends it, not to the worker.")));
  }

  async function sendReply(form) {
    const sel = route(), k = form.dataset.reply, input = form.querySelector("input");
    const text = input.value.replace(/\s+/g, " ").trim();
    if (!sel || !text) return;
    act.replied[k] = { sending: true };
    drawItems(false);
    const out = await post(actUrl(sel, "reply"), { text });
    act.replied[k] = out.ok ? { sent: text } : { error: out.error };
    if (out.ok) delete act.drafts[k];
    drawItems(false);
  }

  /** Keep what has focus in the chat's column (a reply line) across a redraw. */
  function keepFocus(col) {
    const el = document.activeElement;
    const form = el && col.contains(el) && el.closest("[data-reply]");
    if (!form) return () => {};
    const at = [el.selectionStart, el.selectionEnd];
    return () => {
      const again = col.querySelector(`[data-reply="${CSS.escape(form.dataset.reply)}"] input`);
      if (again) {
        again.focus();
        again.setSelectionRange(at[0], at[1]);
      }
    };
  }

  // ----- the composer: tell (a worker; in a reviewer's chat, still its worker) or say -----
  /** Nothing to type to: not in the snapshot (yet), or closed. */
  function offFor(sel) {
    const r = rowFor(sel);
    return !r || r.group === "done";
  }

  function dock(sel, isCoord) {
    const to = isCoord ? `${sel.id}, ${sel.repo}'s coordinator` : `${sel.id}'s worker`;
    const placeholder = act.instead ? "Tell it what to do instead" : `Message ${to}`;
    const off = offFor(sel);
    return h("div", { class: "dock", id: "dock" }, h("div", { class: "col" },
      sel.view === "term" ? h("div", { class: "keys", id: "keys", role: "group", "aria-label": "The prompt's keys", hidden: true }) : "",
      h("form", { class: "composer", id: "composer" },
        h("textarea", { rows: "1", id: "say", placeholder, "aria-label": placeholder, disabled: off || act.sending.has(keyOf(sel)), enterkeyhint: "send" }),
        h("button", { class: "send", type: "submit", id: "send", "aria-label": "Send", disabled: true }, svg(ICON.up))),
      hintEl(sel, isCoord, off)));
  }

  function hintEl(sel, isCoord, off) {
    const words = act.hint ? act.hint.text
      : off ? "It isn't running: there's nothing to type to."
      : act.prompt && act.prompt.who === (isCoord ? "coordinator" : sel.who)
        ? `Answer ${sel.view === "term" ? "its prompt with the keys" : "the card"} above first: nothing is typed into a prompt.`
      : isCoord ? "Typed into its pane as bullpen say types it: once its input is empty, on one line."
      : sel.who === "reviewer" ? "This goes to its worker, as the board's t does: on one line."
      : "Typed into its pane as bullpen tell types it, on one line; never into something half-typed there.";
    return h("div", { class: act.hint && act.hint.warn ? "hint warn" : "hint", id: "hint" }, words);
  }

  function drawHint() {
    const sel = route(), old = $("hint");
    if (sel && old) old.replaceWith(hintEl(sel, isCoordId(sel.id), offFor(sel)));
  }

  /** The dock again (its placeholder changed), keeping what's typed. */
  function drawDockAgain() {
    const sel = route(), old = $("dock");
    if (!sel || !old) return;
    const typed = $("say").value;
    old.replaceWith(dock(sel, isCoordId(sel.id)));
    $("say").value = typed;
    $("say").focus();
    sized();
    drawKeys();
  }

  /** The textarea as tall as what's in it (up to six lines), and Send only with words. */
  function sized() {
    const ta = $("say");
    if (!ta) return;
    ta.rows = Math.min(6, Math.max(1, ta.value.split("\n").length));
    $("send").disabled = ta.disabled || !ta.value.trim();
  }

  async function sendTell() {
    const sel = route(), ta = $("say");
    if (!sel || !ta || ta.disabled) return;
    const text = ta.value.replace(/\s*\n\s*/g, " ").trim(); // one line: a line break is a space
    if (!text) return;
    const key = keyOf(sel), raw = ta.value;
    act.sending.add(key);
    ta.disabled = true;
    sized();
    const out = await post(actUrl(sel, "tell"), { text });
    act.sending.delete(key);
    if (route() && keyOf(route()) !== key) return;
    const now = $("say"); // the one on the page: going to >_ or back drew it again meanwhile
    if (now) now.disabled = offFor(sel);
    if (out.ok) {
      if (now && now.value.startsWith(raw)) now.value = now.value.slice(raw.length).trimStart(); // what's typed since stays
      act.sent.push({ key, text, at: Date.now() });
      act.hint = { text: out.said ? `${upper(out.said)}.` : "Sent." };
      if (act.instead) {
        act.instead = false;
        drawDockAgain();
      }
      drawItems(true);
    } else act.hint = { text: out.error || "It wasn't sent.", warn: true };
    drawHint();
    sized();
    if ($("say")) $("say").focus();
  }

  // ----- what the person does -----
  document.addEventListener("click", (e) => {
    const t = e.target;
    const btn = t.closest("[data-act]");
    if (btn) return void (btn.disabled || onAction(btn.dataset.act));
    const opt = t.closest("[data-press]");
    if (opt) return void (opt.disabled || press(opt.dataset.press, opt.dataset.prompt, opt.dataset.label));
    const yes = t.closest("[data-confirm]");
    if (yes) return confirmed(yes.dataset.confirm === "yes");
    if (t.closest("[data-close]")) {
      act.drawer = null;
      return drawDrawer();
    }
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

  document.addEventListener("keydown", (e) => {
    if (e.target.id === "say" && e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      sendTell();
    } else if (e.key === "Escape" && !pal.on && (act.confirm || act.drawer)) {
      if (act.confirm) confirmed(false);
      else {
        act.drawer = null;
        drawDrawer();
      }
    }
  });

  // ---------- >_: the pane's screen ----------
  let screen = null; // the screen the `screen` events last brought: {key, lines, at, prompt, error}
  let charWidth = 0; // a character's width in the screen's face at 1px, measured once

  /** >_ in place of the chat: whose pane it is, its screen, and under it the prompt's
   * keys and the line to type to it. */
  function termView(sel, isCoord) {
    const whose = isCoord ? `${sel.id}'s pane` : `${sel.id}'s ${sel.who} pane`;
    return [
      h("div", { class: "term-bar" }, h("span", { class: "live on" }), h("span", {}, `Live from Rex: ${whose}`), h("span", { class: "at num", id: "screen-at" })),
      h("div", { class: "term", id: "term" }, h("pre", { class: "screen", id: "screen" })),
      dock(sel, isCoord),
    ];
  }

  function heardScreen(key, data) {
    let s;
    try { s = JSON.parse(data); } catch (e) { return; }
    for (const [id, pr] of Object.entries(act.pressed)) if (pr.sent) delete act.pressed[id]; // the screen went on: its keys work again
    screen = { key, lines: s.lines || [], at: s.at, prompt: s.prompt || null, error: s.error || null };
    if (!screen.prompt) promptGone();
    drawScreen();
  }

  /** The screen's lines into >_ (at the bottom stays at the bottom), at a size that fits
   * them across, and the prompt's keys under it. */
  function drawScreen() {
    const pre = $("screen"), box = $("term"), sel = route();
    if (!pre || !sel) return;
    const s = screen && screen.key === keyOf(sel) ? screen : null;
    const atEnd = !s || box.scrollHeight - box.scrollTop - box.clientHeight < 40;
    pre.classList.toggle("note", !s || !!s.error || !s.lines.length);
    if (!s) pre.textContent = "Reading its screen…";
    else if (s.error) pre.textContent = `Its screen can't be read: ${s.error}`;
    else if (!s.lines.length) pre.textContent = "Its screen is empty.";
    else pre.innerHTML = s.lines.join("\n"); // escaped by the server's screen.rs: spans with classes, and text
    fit(pre);
    if (atEnd) box.scrollTop = box.scrollHeight;
    $("screen-at").textContent = s && s.at ? `read at ${new Date(s.at).toLocaleTimeString()}` : "";
    drawKeys();
  }

  /** The prompt's options as keys, each its key and its label, pressed in its pane as a
   * card's are (press): the screen's own prompt, so they match what it shows. */
  function drawKeys() {
    const keys = $("keys"), sel = route();
    if (!keys || !sel) return;
    const p = screen && screen.key === keyOf(sel) ? screen.prompt : null;
    const opts = p && Array.isArray(p.options) ? p.options : [];
    const pr = (p && act.pressed[p.id]) || {};
    keys.hidden = !opts.length;
    keys.replaceChildren(
      act.refused ? h("p", { class: "bad" }, `${act.refused}. These are the keys of the prompt there now.`) : "",
      ...opts.map(([key, label]) => h("button", { class: "key", type: "button", "data-press": key, "data-prompt": p.id, "data-label": label,
        disabled: !!(pr.sending || pr.sent), "aria-pressed": String(pr.key === key) }, h("span", { class: "kbd" }, key), h("span", {}, label))),
      pr.sending ? h("span", { class: "pressing" }, pressedLine(p)) : "");
    drawHint();
  }

  /** The screen's face at the size that fits its widest line (80 columns at least)
   * across the view, from 9 to 13 px: below that a phone scrolls it sideways. */
  function fit(pre) {
    if (!charWidth) {
      const probe = h("span", { class: "probe" }, "M".repeat(100));
      pre.append(probe);
      charWidth = probe.getBoundingClientRect().width / 100 / 100 || 0.6;
      probe.remove();
    }
    const cols = Math.max(80, ...pre.textContent.split("\n").map((l) => [...l].length));
    const css = getComputedStyle(pre);
    const room = pre.parentElement.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight);
    const size = Math.min(13, Math.max(9, Math.floor((room / (cols * charWidth)) * 10) / 10));
    pre.style.fontSize = `${size}px`; // set through the CSSOM: the page has no style attributes
  }

  window.addEventListener("resize", () => {
    const pre = $("screen");
    if (pre) fit(pre);
  });

  // ---------- ⌘K ----------
  /** The next that needs you after the one shown, as go --next takes them. */
  function nextNeeding() {
    const needs = rows.filter((r) => r.group === "needs");
    if (!needs.length) return null;
    const at = needs.findIndex((r) => isSel(r, route()));
    return needs[(at + 1) % needs.length];
  }

  function palRows() {
    const q = pal.q.trim().toLowerCase();
    const hits = rows.filter((r) => !q || `${r.id} ${r.title} ${r.repo}`.toLowerCase().includes(q));
    const out = [];
    const next = !q && nextNeeding();
    if (next) out.push({ head: "Go" }, { row: next, key: "n", text: `The next that needs you: ${next.id}${next.since ? `, waiting ${ago(next.since)}` : ""}` });
    for (const [g, name] of GROUPS) {
      const these = hits.filter((r) => r.group === g);
      if (these.length) out.push({ head: g === "done" ? "Done" : name }, ...these.map((r) => ({ row: r })));
    }
    return out;
  }

  /** Text with what matches the search underlined, as text nodes. */
  function marked(text, q) {
    if (!q) return [text];
    const out = [], low = text.toLowerCase();
    let at = 0, i;
    while (q && (i = low.indexOf(q, at)) >= 0) {
      out.push(text.slice(at, i), h("mark", {}, text.slice(i, i + q.length)));
      at = i + q.length;
    }
    out.push(text.slice(at));
    return out;
  }

  function drawPalette() {
    $("veil").classList.toggle("on", pal.on);
    if (!pal.on) return;
    const list = $("pal-list"), q = pal.q.trim().toLowerCase();
    const items = palRows();
    const picks = items.filter((x) => x.row);
    pal.i = Math.min(pal.i, Math.max(0, picks.length - 1));
    let n = 0;
    const kids = items.map((x) => {
      if (x.head) return h("div", { class: "pal-h" }, x.head);
      const r = x.row, hl = n++ === pal.i;
      return h("a", { class: hl ? "pal-row hl" : "pal-row", href: hashOf(r.repo, r.id, "worker"), "data-pick": n - 1 },
        mark(r.mark), h("span", { class: "id" }, x.key || r.id),
        h("span", { class: "tt" }, x.text ? x.text : marked(r.title, q)), h("span", { class: "rp" }, x.text ? "" : r.repo));
    });
    if (!picks.length) kids.push(h("div", { class: "pal-none" }, q ? `Nothing open or closed lately matches “${pal.q}”.` : "Nothing to jump to yet."));
    list.replaceChildren(...kids);
    const hl = list.querySelector(".hl");
    if (hl) hl.scrollIntoView({ block: "nearest" });
    pal.picks = picks;
  }

  function openPalette(on) {
    pal.on = on;
    pal.q = "";
    pal.i = 0;
    $("pal-in").value = "";
    drawPalette();
    if (on) $("pal-in").focus();
  }

  function goTo(r) {
    if (!r) return;
    openPalette(false);
    location.hash = hashOf(r.repo, r.id, "worker");
  }

  // ---------- what the person does ----------
  document.addEventListener("click", (e) => {
    const tools = e.target.closest("[data-tools] > button");
    if (tools) {
      const box = tools.parentElement, id = box.dataset.tools;
      if (opened.has(id)) opened.delete(id);
      else opened.add(id);
      box.classList.toggle("open", opened.has(id));
      tools.setAttribute("aria-expanded", String(opened.has(id)));
      return;
    }
    if (e.target.closest("#earlier")) return void readEarlier();
    if (e.target.closest("#jump")) return openPalette(true);
    if (e.target.closest("#theme")) return toggleTheme();
    if (e.target.closest(".pal-row")) return openPalette(false);
    if (e.target.id === "veil") openPalette(false);
  });

  $("pal-in").addEventListener("input", (e) => {
    pal.q = e.target.value;
    pal.i = 0;
    drawPalette();
  });

  document.addEventListener("keydown", (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      return openPalette(!pal.on);
    }
    if (pal.on) {
      const picks = pal.picks || [];
      if (e.key === "Escape") openPalette(false);
      else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && picks.length) {
        e.preventDefault();
        pal.i = (pal.i + (e.key === "ArrowDown" ? 1 : -1) + picks.length) % picks.length;
        drawPalette();
      } else if (e.key === "Enter" && picks[pal.i]) {
        e.preventDefault();
        goTo(picks[pal.i].row);
      }
      return;
    }
    const typing = e.target.closest && e.target.closest("input, textarea, [contenteditable]");
    if (e.key === "n" && !typing && !e.metaKey && !e.ctrlKey && !e.altKey) goTo(nextNeeding());
  });

  function toggleTheme() {
    const root = document.documentElement;
    const now = root.dataset.theme || (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
    root.dataset.theme = now === "dark" ? "light" : "dark";
    try { localStorage.setItem("theme", root.dataset.theme); } catch (e) { /* kept for this visit only */ }
  }

  function picked() {
    const sel = route();
    if (shown === undefined || shown !== keyOf(sel)) {
      shown = keyOf(sel);
      shownView = sel && sel.view;
      chat = null;
      resetActs(sel);
      screen = null;
      drawSide();
      drawMain();
      watch(sel);
      if (sel) readChat(sel);
    } else if (sel && sel.view !== shownView) {
      // the chat or >_ for the same agent: the chat is kept, the stream opened again for the screen or without it
      shownView = sel.view;
      screen = null;
      act.prompt = null; // the stream opened again sends it, if it's still there
      promptGone();
      const typed = $("say") ? $("say").value : "";
      drawMain();
      if ($("say")) $("say").value = typed;
      sized();
      drawConfirm();
      drawDrawer();
      watch(sel);
    }
  }

  try {
    const t = localStorage.getItem("theme");
    if (t === "light" || t === "dark") document.documentElement.dataset.theme = t;
  } catch (e) { /* the system's theme */ }
  window.addEventListener("hashchange", picked);
  setInterval(drawSide, 30 * 1000); // ages move on
  picked();
  readFleet();
})();
