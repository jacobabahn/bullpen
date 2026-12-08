// A thread's header, its ⋯ menu, and the strip above the message box with what there is to
// decide: what each shows, what its buttons do, and what a snapshot leaves.
"use strict";
const { fleet, blocked, review, LONG, PR } = require("./data.js");

const acts = (v, where) => v.run((s) => [...document.querySelectorAll(`${s} [data-act]`)].map((e) => e.dataset.act), where);
const menu = (v) => v.run(() => !!document.querySelector("#menu:not([hidden])"));
const SLOW = { answer: { ok: true, running: true, act: "1.7" } };

// Each thread: its buttons in the strip, its ⋯ menu's, and the strip's words.
const THREADS = {
  "#bullpen/c4": [[], ["go"]],
  "#orchard/c1": [[], ["go"]], // blocked: any coordinator has it, whatever its state
  "#bullpen/BP-31": [[], ["go"]],
  "#bullpen/BP-28": [["diff", "drop", "resume"], [], "StoppedIts agent exited"],
  "#bullpen/BP-26": [["diff", "tour", "drop", "accept"], [], "ReadyMedium risk8 files, +475 −207Local branch"],
  "#bullpen/BP-26/reviewer": [["diff", "tour", "drop", "accept"], [], "ReadyMedium risk8 files, +475 −207Local branch"],
  "#bullpen/BP-25": [["diff", "tour", "drop", "accept"], [], "ReadyHigh risk8 files, +475 −207Pull request #16"],
  "#bullpen/BP-23": [["diff", "drop", "accept"], [], "Finished1 file, +3 −0"],
  "#bullpen/BP-33": [["diff", "tour"], ["go"], "In reviewFull review on round 1 of 2"],
  "#bullpen/BP-34": [[], ["go"]],
  "#bullpen/BP-37": [[], ["go"]],
  "#bullpen/BP-35": [["drop", "start"], [], "QueuedStarted by itself (L4). Waits on BP-33"],
  "#bullpen/BP-38": [["drop", "start"], [], "QueuedNot started"],
  "#bullpen/BP-30": [[], []],
};

// Each rule, and its check.
module.exports = {
  // ---------- what's there ----------
  "Each status has its buttons in the strip and its ⋯, and the strip's words, in the chat and in >_; with nothing to decide there's no strip": async (t) => {
    const v = await t.open("", { fleet: blocked() });
    for (const view of ["", "/term"]) {
      for (const [hash, [strip, more, words = null]] of Object.entries(THREADS)) {
        await v.go(hash + view);
        t.is(`${hash}${view}`, [await acts(v, "#strip"), await acts(v, "#menu"), await v.count("#more"), await v.text(".strip-words")],
          [strip, more, more.length ? 1 : 0, words]);
      }
    }
  },

  "The header says its ID, where it stands, the model, its repository unless the title names it, and the role only where nothing else does": async (t) => {
    const f = blocked();
    f.repos[0].tasks.find((x) => x.task.id === "BP-33").task.review.model = "sonnet";
    const v = await t.open("", { fleet: f });
    for (const [hash, says] of [["#bullpen/c4", "c4·Working"], ["#bullpen/BP-26", "BP-26·Ready to accept·Opus·bullpen"],
      ["#bullpen/BP-33/reviewer", "BP-33·In review·Sonnet·bullpen"],
      ["#bullpen/c9", "c9·Not running now·bullpen·Coordinator"], ["#bullpen/BP-34/reviewer", "BP-34·Working·bullpen·Reviewer"],
        ["#orchard/c1", "c1·Blocked at a prompt"]]) {
      await v.go(hash);
      t.is(hash, await v.run(() => [...document.querySelectorAll(".about > *")].map((e) => e.textContent).join("·")), says);
    }
    await v.go("#bullpen/BP-25");
    t.is("a long title is one line, whole in its tooltip", await v.run(() => { const e = document.querySelector(".head-title"); return [e.title, e.offsetHeight < 26]; }),
      [LONG, true]);
  },

  "A pull request is a link when its address is a web page's, and the risk's reason is in its tooltip": async (t) => {
    const v = await t.open("#bullpen/BP-25");
    t.is("the link", await v.run(() => { const a = document.querySelector(".strip-words a"); return [a.href, a.target, a.rel, a.textContent]; }),
      [PR, "_blank", "noreferrer", "Pull request #16"]);
    t.is("the reason", await v.run(() => document.querySelector(".strip .risk").title), "changes how accept merges");
    await v.task("BP-25", { pr: "javascript:alert(1)//pull/3" });
    t.is("another kind of address", [await v.count(".strip-words a"), (await v.text(".strip-words")).endsWith("Pull request #3")], [0, true]);
  },

  "The bar is one line of 56 px and nothing in it or the strip is covered, outside the main part or too faint, light and dark, at its least width too": async (t) => {
    for (const [size, theme] of [["wide", "light"], ["small", "dark"], ["small", "light"], ["wide", "dark"]]) {
      const v = await t.open("", { size, theme });
      for (const hash of ["#bullpen/BP-25", "#bullpen/BP-26/reviewer/term", "#bullpen/BP-28", "#bullpen/BP-35", "#bullpen/BP-33"]) {
        await v.go(hash);
        const at = `${hash}, ${size} ${theme}`;
        t.is(`${at}: the bar's height`, await v.run(() => Math.abs(document.querySelector(".head").offsetHeight - 57) <= 1), true);
        t.is(`${at}: covered`, await v.covered(".head a, .head button, #strip button"), []);
        t.is(`${at}: outside`, await v.sideways(), []);
        t.is(`${at}: too faint`, await v.faint(".head, #strip"), []);
      }
    }
  },

  // ---------- what the buttons do ----------
  "Each action posts once, by its button and by its letter, in the chat and in >_": async (t) => {
    const yes = "[data-confirm=yes]";
    const press = (...s) => async (v) => { for (const x of s) await v.click(x); };
    const key = (...k) => (v) => v.key(...k);
    for (const [id, how, post] of [
      ["BP-26", press("#strip [data-act=accept]", yes), "bullpen/BP-26/accept {}"], ["BP-26", key("a", "y"), "bullpen/BP-26/accept {}"],
      ["BP-23", press("#strip [data-act=accept]", yes), "bullpen/BP-23/accept {}"],
      ["BP-28", press("#strip [data-act=resume]"), "bullpen/BP-28/resume {}"], ["BP-28", key("r"), "bullpen/BP-28/resume {}"],
      ["BP-35", press("#strip [data-act=start]"), "bullpen/BP-35/start {}"], ["BP-35", key("s"), "bullpen/BP-35/start {}"],
      ["BP-26", press("#strip [data-act=drop]", yes), "bullpen/BP-26/drop {}"], ["BP-26", key("d", "y"), "bullpen/BP-26/drop {}"],
      ["BP-33/reviewer", press("#more", "#menu [data-act=go]"), 'bullpen/BP-33/go {"who":"reviewer"}'],
      ["c4", press("#more", "#menu [data-act=go]"), 'bullpen/c4/go {"who":"worker"}'],
    ]) {
      const v = await t.open(`#bullpen/${id}${how.length ? "" : "/term"}`, { stage: SLOW });
      await how(v);
      await v.sees(`${post}`, () => stage.posts, [post]);
      await v.p.context().close();
    }
    const v = await t.open("#bullpen/BP-26/term", { stage: SLOW });
    await v.click("#strip [data-act=accept]");
    await v.click(yes);
    await v.sees("accept in >_", () => stage.posts, ["bullpen/BP-26/accept {}"]);
  },

  "While one runs its button says so and spins, none can be pressed, letters do nothing, and a snapshot changes none of that; its end says what it said": async (t) => {
    for (const [id, keys, action, words] of [["BP-26", ["a", "y"], "accept", "Accepting…"], ["BP-28", ["r"], "resume", "Resuming…"],
      ["BP-35", ["s"], "start", "Starting…"], ["BP-26", ["d", "y"], "drop", "Dropping…"]]) {
      const v = await t.open(`#bullpen/${id}`, { stage: SLOW });
      await v.key(...keys);
      const state = () => [[...document.querySelectorAll("#strip span")].map((e) => e.textContent).find((x) => x.endsWith("…")),
        [...document.querySelectorAll("#strip [data-act], #menu [data-act]")].every((e) => e.disabled), !!document.querySelector("#strip .spin"), stage.posts.length];
      await v.sees(`${action}: running`, state, [words, true, true, 1]);
      await v.run(() => { window.was = document.querySelector("#strip .btn"); });
      await v.snapshot(fleet());
      await v.key("a", "d", "v", "r", "s", "y");
      t.is(`${action}: after a snapshot and letters`, [await v.run(state), await v.top(), await v.run(() => document.querySelector("#strip .btn") === window.was)],
        [[words, true, true, 1], "", true]);
      await v.send("done", { act: "1.6", repo: "bullpen", task: id, action, ok: true, said: "another's" });
      t.is(`${action}: another page's end isn't its`, await v.run(state), [words, true, true, 1]);
      await v.send("done", { act: "1.7", repo: "bullpen", task: id, action, ok: false, error: "it can't" });
      await v.sees(`${action}: over`, () => [document.querySelectorAll("#strip :disabled").length, document.getElementById("toast").textContent], [0, `${id}: it can't`]);
    }
  },

  "A drop the worktree refuses asks again in the strip, to drop anyway, with the reason; dropping says so on its button": async (t) => {
    const v = await t.open("#bullpen/BP-28", { stage: SLOW });
    await v.click("#strip [data-act=drop]");
    await v.click("[data-confirm=yes]");
    await v.sees("on Drop", () => [document.querySelector("#strip [data-act=drop]").textContent, !!document.querySelector("#strip [data-act=drop] .spin")], ["Dropping…", true]);
    await v.sees("it's running", () => (act.running.get("bullpen/BP-28") || {}).id, "1.7");
    await v.send("done", { act: "1.7", repo: "bullpen", task: "BP-28", action: "drop", ok: false, error: "uncommitted changes", force: true });
    t.is("what it asks", [await v.text("#confirm .ask"), await v.text("#confirm .bad"), await v.run(() => document.getElementById("confirm").matches(".strip.risky"))],
      ["Discard uncommitted changes?", "uncommitted changes", true]);
    await v.click("[data-confirm=yes]");
    await v.sees("with force", () => stage.posts[1], 'bullpen/BP-28/drop {"force":true}');
  },

  "An action whose end comes before its answer, or that a restarted server took, isn't lost": async (t) => {
    let v = await t.open("#bullpen/BP-28", { stage: { ...SLOW, holding: "act" } });
    await v.key("r");
    await v.send("done", { act: "1.7", repo: "bullpen", task: "BP-28", action: "resume", ok: true, said: "Resumed BP-28" });
    await v.run(() => stage.release());
    await v.sees("ended first", () => [act.running.size, document.getElementById("toast").textContent], [0, "Resumed BP-28"]);
    v = await t.open("#bullpen/BP-28", { stage: { answer: { ok: true, running: true, act: "2.1" } } });
    await v.key("r");
    await v.sees("taken by the new run", () => (act.running.get("bullpen/BP-28") || {}).id, "2.1");
    await v.stage({ run: "2" });
    await v.snapshot(fleet());
    t.is("its first event forgets nothing of its own", await v.run(() => act.running.size), 1);
    await v.stage({ run: "3" });
    await v.snapshot(fleet());
    t.is("the next run's forgets it", [await v.run(() => act.running.size), await v.count("#strip :disabled")], [0, 0]);
  },

  // ---------- the menu ----------
  "⋯ opens on its first item, by a press, Enter, Space or ↓, and closes on Esc, Tab, Shift+Tab, ⋯ again, a press outside, ⌘K, the list, >_ or another task": async (t) => {
    const v = await t.open("#bullpen/BP-33");
    for (const open of ["click", "Enter", "Space", "ArrowDown"]) {
      await v.focus("#more");
      await (open === "click" ? v.click("#more") : v.key(open));
      t.is(`by ${open}`, [await menu(v), await v.at()], [true, "go"]);
      await v.key("Escape");
      t.is("Esc goes back to ⋯", [await menu(v), await v.at()], [false, "more-btn"]);
    }
    for (const [how, does, at] of [["Shift+Tab", (x) => x.key("Shift+Tab"), "more-btn"], ["Tab", (x) => x.key("Tab"), null], ["⋯", (x) => x.click("#more"), null],
      ["a press outside", (x) => x.p.mouse.click(700, 400), null],
      ["⌘K", (x) => x.key("Control+k"), "pal-in"], ["the list", (x) => x.key("?"), null], [">_", (x) => x.click('.head [data-m="term"]'), null],
        ["another task", (x) => x.go("#bullpen/BP-34"), null]]) {
      const w = await t.open("#bullpen/BP-33");
      await w.click("#more");
      t.is(`open, before ${how}`, await menu(w), true);
      await does(w);
      await w.sees(`closed by ${how}`, () => !!document.querySelector("#menu:not([hidden])"), false);
      if (at) t.is(`the keyboard after ${how}`, await w.at(), at);
      await w.key("Escape");
      if (["⌘K", "the list"].includes(how)) t.is(`and back on ⋯ after ${how}`, await w.at(), "more-btn");
      await w.p.context().close();
    }
  },

  "Shift+Tab from ⋯ goes on back, with its menu open or not": async (t) => {
    const v = await t.open("#bullpen/BP-33");
    await v.focus("#more");
    await v.key("Shift+Tab");
    t.is("closed", await v.at(), "term");
    await v.run(() => { act.running.set("bullpen/BP-33", { action: "tour", id: "1", early: [] }); drawHead(); });
    await v.click("#more");
    t.is("open with nothing to press: on ⋯", [await menu(v), await v.at()], [true, "more-btn"]);
    await v.key("Shift+Tab");
    t.is("open", [await menu(v), await v.at()], [false, "term"]);
  },

  "In the menu no letter works": async (t) => {
    const v = await t.open("#bullpen/BP-33");
    for (const k of "advgnjsriy") {
      await v.click("#more");
      await v.key(k);
      t.is(k, [await menu(v), await v.top(), await v.at(), await v.hash(), await v.posts()], [true, "menu", "go", "#bullpen/BP-33", []]);
      await v.key("Escape");
    }
  },

  "A snapshot leaves the menu open and the keyboard in it; with nothing left in it ⋯ goes": async (t) => {
    const v = await t.open("#bullpen/BP-33");
    await v.click("#more");
    await v.run(() => { window.was = document.activeElement; });
    await v.snapshot(fleet());
    t.is("the same", [await menu(v), await v.run(() => document.activeElement === window.was)], [true, true]);
    await v.task("BP-33", { status: "done" });
    t.is("nothing left", [await v.count("#more"), await v.at()], [0, "page"]);
    await v.key("k");
    t.is("and the letters work", (await v.at()) !== "page", true);
  },

  "Open in Rex closes the menu, goes back to ⋯ and posts once; while an action runs the menu opens on ⋯ with it off, and Esc closes it": async (t) => {
    const v = await t.open("#bullpen/c4");
    await v.click("#more");
    await v.key("Enter");
    await v.sees("Open in Rex", () => stage.posts, ['bullpen/c4/go {"who":"worker"}']);
    t.is("after it", [await menu(v), await v.at()], [false, "more-btn"]);
    const w = await t.open("#bullpen/BP-33");
    await w.run(() => { act.running.set("bullpen/BP-33", { action: "tour", id: "1", early: [] }); drawHead(); });
    t.is("running", await w.run(() => document.querySelector("#menu [data-act=go]").disabled), true);
    await w.click("#more");
    t.is("the menu", [await menu(w), await w.at()], [true, "more-btn"]);
    await w.key("Escape");
    t.is("Esc", await menu(w), false);
  },

  "A question is in the board's words, in the strip in place of its buttons; its edge green, or red on a red wash when it's risky": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    const look = () => {
      const token = (name) => { const e = document.body.appendChild(document.createElement("i")); e.className = "probe"; e.style.color = `var(${name})`; const c = getComputedStyle(e).color; e.remove(); return c; };
      const s = getComputedStyle(document.getElementById("confirm"));
      return [s.backgroundColor === token("--red-wash") ? "red wash" : s.backgroundColor === token("--raised") ? "raised" : s.backgroundColor,
        s.borderTopColor === token("--line-2") ? "plain edge" : "tinted edge"];
    };
    t.is("Drop is in red ink", await v.run(() => {
      const e = document.body.appendChild(document.createElement("i")); e.style.color = "var(--red-ink)"; const red = getComputedStyle(e).color; e.remove();
      return getComputedStyle(document.querySelector("#strip [data-act=drop]")).color === red;
    }), true);
    for (const [key, words, red, verb] of [["a", "Accept and merge into main?", false, "Accept"], ["d", "Drop it?", true, "Drop"]]) {
      await v.key(key);
      t.is(key, [await v.text("#confirm .ask"), await v.run(() => document.getElementById("confirm").matches("#strip > .strip.asking")),
        await v.run(() => document.getElementById("confirm").matches(".risky")), await v.count("#confirm .btn.red"), await v.count("#strip [data-act]"),
        await v.text("#confirm [data-confirm=yes]"), await v.count(".confirm")], [words, true, red, red ? 1 : 0, 0, verb, 0]);
      await v.sees(`${key}: its look`, look, [red ? "red wash" : "raised", "tinted edge"]);
      await v.key("Escape");
      t.is(`${key}: Esc puts the buttons back, and the keyboard`, [await v.count("#confirm"), await v.count("#strip [data-act]"), await v.at()], [0, 4, "page"]);
    }
    await v.click("#strip [data-act=drop]");
    await v.key("Escape");
    t.is("pressed, Esc puts the keyboard back on it", await v.at(), "drop");
  },

  // ---------- >_, Worker/Reviewer ----------
  ">_ goes to the screen and back and keeps the keyboard, what's typed and whose chat it is": async (t) => {
    const v = await t.open("#bullpen/BP-33/reviewer");
    await v.p.fill("#say", "hello");
    for (const [key, hash, pressed] of [["Enter", "#bullpen/BP-33/reviewer/term", "true"], ["Space", "#bullpen/BP-33/reviewer", "false"]]) {
      await v.focus('.head [data-m="term"]');
      await v.key(key);
      await v.sees(key, () => [location.hash, document.querySelector('.head [data-m="term"]').getAttribute("aria-pressed")], [hash, pressed]);
      t.is(`the keyboard and what's typed, after ${key}`, [await v.at(), await v.p.inputValue("#say")], ["term", "hello"]);
    }
    await v.go("#bullpen/BP-33/term");
    await v.click(".head .seg a:nth-child(2)");
    await v.sees("Reviewer stays in >_", () => location.hash, "#bullpen/BP-33/reviewer/term");
  },

  "Worker/Reviewer coming and going, or ⋯, leaves the keyboard on the header's other buttons": async (t) => {
    for (const hash of ["#bullpen/BP-34", "#bullpen/BP-34/term"]) {
      for (const on of ['[data-m="term"]', "#more"]) {
        const v = await t.open(hash);
        await v.focus(`.head ${on}`);
        await v.run(() => { window.was = document.activeElement; });
        const same = () => v.run(() => [document.activeElement === window.was, !!document.querySelector(".head .seg")]);
        const f = await v.task("BP-34", { review });
        t.is(`${on} in ${hash}: the switch comes`, await same(), [true, true]);
        await v.snapshot(fleet());
        t.is(`${on} in ${hash}: it goes`, await same(), [true, false]);
        if (on === "#more") continue;
        await v.task("BP-34", { status: "done" }, f);
        await v.snapshot(fleet());
        t.is(`${on} in ${hash}: ⋯ goes and comes`, (await same())[0], true);
      }
    }
  },

  // ---------- the strip ----------
  "A chat, or a screen, at its end stays there when the strip comes and goes, and one scrolled up stays where it is": async (t) => {
    for (const hash of ["#bullpen/BP-34", "#bullpen/BP-34/term"]) {
      const v = await t.open(hash);
      for (const status of ["ready", "working", "stopped", "review", "todo", "finished", "working"]) {
        await v.task("BP-34", { status });
        t.is(`${hash} at its end, to ${status}`, await v.atEnd(), true);
      }
      await v.run(() => { (document.getElementById("scroll") || document.getElementById("term")).scrollTop = 60; });
      await v.task("BP-34", { status: "ready" });
      t.is(`${hash} scrolled up`, await v.run(() => (document.getElementById("scroll") || document.getElementById("term")).scrollTop), 60);
    }
  },

  "The keyboard stays on the strip's button over a snapshot, and goes to the page, not another button, when that one goes or can't be pressed": async (t) => {
    const v = await t.open("#bullpen/BP-26", { stage: SLOW });
    await v.focus("#strip [data-act=tour]");
    await v.snapshot(fleet());
    t.is("over a snapshot", await v.at(), "tour");
    await v.task("BP-26", { status: "stopped" });
    t.is("its button went", await v.at(), "page");
    await v.focus("#strip [data-act=resume]");
    await v.key("Enter");
    await v.sees("pressed, it can't be pressed again", () => document.activeElement === document.body, true);
  },

  "A toast stays above the strip and off its buttons, whichever came first, and wherever the strip moves": async (t) => {
    const clear = (v, what) => v.sees(what, () => {
      const toastAt = document.getElementById("toast").getBoundingClientRect(), strip = document.querySelector(".strip").getBoundingClientRect();
      return [document.getElementById("toast").matches(".on"), toastAt.bottom <= strip.top];
    }, [true, true]).then(async () => t.is(`${what}: covered`, await v.covered("#strip button"), []));
    for (const [size, view] of [["wide", ""], ["wide", "/term"], ["phone", ""], ["narrow", "/term"]]) {
      const v = await t.open("#bullpen/BP-34" + view, { size, clock: true });
      await v.run(() => toast("BP-12: the branch conflicts with main and can't be merged as it is. Send it back.", true));
      await v.task("BP-34", { status: "ready", review });
      await clear(v, `${size}${view}: it's ready under one`);
      await v.p.fill("#say", "a\nb\nc\nd");
      await clear(v, `${size}${view}: the box grows`);
      await v.size(v.p.viewportSize().width, 540);
      await clear(v, `${size}${view}: the window changes`);
      await v.go(`#bullpen/BP-28${view}`);
      await clear(v, `${size}${view}: another is opened`);
      await v.go("#bullpen/BP-37");
      t.is(`${size}${view}: with no strip, where it was`, await v.run(() => document.getElementById("toast").style.bottom), "");
      await v.go("#bullpen/BP-26");
      await v.run(() => toast("BP-26: no"));
      await clear(v, `${size}${view}: one over a strip`);
    }
  },

  "A header and strip patched from one status to another are as ones drawn fresh": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    for (const status of ["ready", "stopped", "review", "finished", "todo", "needs", "triage", "working", "done", "ready"]) {
      await v.task("BP-34", { status, ...(status === "ready" ? { risk: { level: "low" }, diffstat: "1 file", pr: "https://example.test/pull/3", review } : {}) });
      t.is(`to ${status}`, await v.run(() => {
        const plain = (el) => {
          const c = el.cloneNode(true);
          for (const e of [c, ...c.querySelectorAll("*")]) {
            const all = [...e.attributes].sort((a, b) => (a.name < b.name ? -1 : 1));
            for (const a of all) e.removeAttribute(a.name);
            for (const a of all) e.setAttribute(a.name, a.value);
          }
          return c.outerHTML;
        };
        const r = rowFor(route()), strip = stripEl(r), at = document.querySelector("#strip").firstChild;
        return [plain(document.querySelector(".head")) === plain(header(route(), r)), strip ? plain(at) === plain(strip) : !at];
      }), [true, true]);
    }
  },
};
