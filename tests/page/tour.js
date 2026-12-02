// The tour (g), in the chat's place: a step at a time, its keys, the place it opens at, its
// comments, what to check and its end, the tours that aren't there yet, and on a phone.
"use strict";

const LONG_LINE = "    let line = " + "\"a long line that doesn't wrap\" + ".repeat(12) + "1;";
const CODE = { change: { files: [{ path: "core/src/chat.rs", added: 2, removed: 1, hunks: [{ at: "@@ -53,3 +53,4 @@ fn last",
  lines: [" fn last() {", "-    old()", "+    new()", `+${LONG_LINE}`, " }"] }] }] } };
const TOUR = () => ({ state: "current", commit: "c0ffee", at: 1, comments: 0, drafts: [], steps: [
  { n: 1, title: "Which conversation is a coordinator's own", html: "<p>The session recorded last wins.</p>",
    check: "The tie-break relies on None sorting below Some.", check_html: "<p>The tie-break relies on <code>None</code> sorting below <code>Some</code>.</p>" },
  { n: 2, title: "The Stop hook finds every repo", html: "<p>Its pane names one repo.</p>", check: "", check_html: "" },
  { n: 3, title: "find refuses an old title match", html: "<p>Workers aren't affected.</p>",
    check: "A dropped repo keeps a live wait.", check_html: "<p>A dropped repo keeps a live wait.</p>" },
] });
const draft = (id, step, text, title = TOUR().steps[step - 1].title) => ({ id, step, title, text, here: true });

const open = (t, more = {}, opts = {}) => t.open("#bullpen/BP-26", { ...opts, stage: { tour: TOUR(), stepCode: { 1: CODE }, ...more } });
/** Open its tour (g), once its step is drawn. */
async function tour(v) {
  await v.key("g");
  await v.sees("the tour is open", () => !!document.querySelector("#drawer.tour .tour-f"), true);
  return v;
}
const where = (v) => v.run(() => [document.querySelector(".tour-note h3") ? document.querySelector(".tour-note h3").textContent
  : document.querySelector(".tour-end h3").textContent, document.querySelector(".tour-sub").textContent]);
const marks = (v) => v.run(() => [...document.querySelectorAll(".tour-marks button")].map((b) => b.dataset.s || "-").join(" "));
const places = (v) => v.run(() => stage.posts.filter((p) => p.includes("/place ")).map((p) => JSON.parse(p.split(" ").slice(1).join(" ")).step));

module.exports = {
  "The tour is in the chat's place, a step at a time: its title, note, what to check and its code, from git": async (t) => {
    const v = await tour(await open(t));
    t.is("over the chat, not beside it", await v.run(() => {
      const m = document.getElementById("main").getBoundingClientRect(), r = document.getElementById("drawer").getBoundingClientRect();
      return [r.left === m.left, r.right === m.right, r.top === m.top, r.bottom === m.bottom];
    }), [true, true, true, true]);
    t.is("where", await where(v), ["Which conversation is a coordinator's own", "BP-26 · Tour, step 1 of 3"]);
    t.is("its check, in an amber box", await v.text(".tour-check"), "The tie-break relies on None sorting below Some.");
    await v.sees("its lines: numbered in the new file, a removed one not, on green and red", () => [...document.querySelectorAll(".tour-code .ln")]
      .map((e) => [e.className, e.querySelector(".g").textContent, e.querySelector(".s").textContent]),
    [["ln hh", "", ""], ["ln", "53", ""], ["ln del", "", "−"], ["ln add", "54", "+"], ["ln add", "55", "+"], ["ln", "56", ""]]);
    t.is("a long line doesn't wrap: its box scrolls sideways, and nothing else does", await v.run(() => {
      const ls = document.querySelector(".tour-code .ls"), ln = document.querySelectorAll(".tour-code .ln")[4];
      return [ls.scrollWidth > ls.clientWidth + 100, ln.offsetHeight < 30, document.documentElement.scrollWidth <= innerWidth];
    }), [true, true, true]);
    t.is("read from git: the tour, then its step and the next", await v.run(() => stage.toured), ["tour", "step 1", "step 2"]);
    t.is("nothing faint, light", await v.faint("#drawer"), []);
    const d = await tour(await open(t, {}, { theme: "dark" }));
    t.is("nothing faint, dark", await d.faint("#drawer"), []);
  },

  "Back and Next move, Next naming the next step; so do → ← j k and the marks, each move kept as the place": async (t) => {
    const v = await tour(await open(t));
    t.is("at the first", [await v.run(() => document.querySelector("[data-tour=back]").disabled), await v.text("[data-tour=next] .nx"), await marks(v)],
      [true, "Next: The Stop hook finds every repo", "here - -"]);
    await v.click("[data-tour=next]");
    t.is("Next", (await where(v))[1], "BP-26 · Tour, step 2 of 3");
    t.is("seen, here, not yet", await marks(v), "seen here -");
    await v.key("j");
    t.is("j", (await where(v))[1], "BP-26 · Tour, step 3 of 3");
    t.is("the last names the end", await v.text("[data-tour=next] .nx"), "Next: the end");
    await v.key("ArrowRight");
    t.is("→: the end", (await where(v))[0], "That's the whole change");
    t.is("no Next past the end", await v.count("[data-tour=next]"), 0);
    await v.key("ArrowRight");
    await v.key("k");
    t.is("k", (await where(v))[1], "BP-26 · Tour, step 3 of 3");
    await v.key("ArrowLeft");
    await v.click("[data-tour=back]");
    t.is("← and Back", (await where(v))[1], "BP-26 · Tour, step 1 of 3");
    await v.click(".tour-marks [data-to='3']");
    t.is("a mark", [(await where(v))[1], await marks(v)], ["BP-26 · Tour, step 3 of 3", "seen seen here"]);
    t.is("each place kept", await places(v), [1, 2, 3, 4, 3, 2, 1, 3]);
    await v.key("Escape");
    t.is("esc: back to the chat", [await v.top(), await v.count("#drawer")], ["", 0]);
  },

  "It opens again at the place kept, the steps behind it seen": async (t) => {
    const v = await tour(await open(t, { tour: { ...TOUR(), at: 3 } }));
    t.is("resumed", [(await where(v))[1], await marks(v)], ["BP-26 · Tour, step 3 of 3", "seen seen here"]);
    const end = await tour(await open(t, { tour: { ...TOUR(), at: 4 } }));
    t.is("at the end", (await where(end))[0], "That's the whole change");
    const past = await tour(await open(t, { tour: { ...TOUR(), at: 9 } }));
    t.is("past it: the end", (await where(past))[0], "That's the whole change");
  },

  "c drafts a comment in place: ⏎ saves it with tour-comment, it shows under its step, and Remove takes it away": async (t) => {
    const v = await tour(await open(t));
    await v.key("c");
    t.is("the box, typed in", await v.at(), "tour-say");
    await v.type("Keep line 26.");
    await v.key("Shift+Enter");
    await v.type("And log it.");
    await v.stage({ tour: { ...TOUR(), drafts: [draft(1, 1, "Keep line 26.\nAnd log it.")] } }); // as bullpen has it after
    await v.key("Enter");
    await v.sees("saved", () => stage.posts.filter((p) => !p.includes("/place ")), ['bullpen/BP-26/comment {"step":1,"text":"Keep line 26.\\nAnd log it."}']);
    await v.sees("under its step, the box gone", () => [[...document.querySelectorAll(".tour-note .tour-draft-t")].map((e) => e.textContent),
      document.querySelectorAll("#tour-say").length], [["Keep line 26.\nAnd log it."], 0]);
    await v.key("j");
    t.is("not on another step", await v.count(".tour-note .tour-draft"), 0);
    await v.key("k");
    await v.stage({ tour: TOUR() });
    await v.click("[data-uncomment='1']");
    await v.sees("removed", () => [stage.posts[stage.posts.length - 1], document.querySelectorAll(".tour-draft").length], ['bullpen/BP-26/uncomment {"n":1}', 0]);
    await v.click("[data-tour=comment]");
    await v.type("Never mind");
    await v.key("Escape");
    t.is("esc drops what's typed, and the tour stays", [await v.count("#tour-say"), await v.top()], [0, "drawer"]);
    t.is("letters typed in it did nothing", (await where(v))[1], "BP-26 · Tour, step 1 of 3");
  },

  "The end ticks every check (kept per tour in this browser), Ask the worker drafts a comment on its step, and comments can be sent": async (t) => {
    const v = await tour(await open(t, { tour: { ...TOUR(), at: 4 } }));
    const rows = () => v.run(() => [...document.querySelectorAll(".tour-checks li")].map((e) => [e.querySelector(".say").textContent,
      e.querySelector(".tick").getAttribute("aria-checked"), e.querySelector(".to").textContent]));
    t.is("each check, none ticked", await rows(), [["The tie-break relies on None sorting below Some.", "false", "Step 1: Which conversation is a coordinator's own"],
      ["A dropped repo keeps a live wait.", "false", "Step 3: find refuses an old title match"]]);
    t.is("no comments: Accept", [await v.text(".tour-all p"), await v.run(() => [...document.querySelectorAll(".tour-end .row-b .btn")].map((b) => [b.textContent, b.className]))],
      ["No comments.", [["Accept", "btn go"]]]);
    await v.click("[data-tick='3']");
    t.is("ticked", (await rows())[1][1], "true");
    t.is("kept in the page, not bullpen", [await v.kept("tour-ticks bullpen/BP-26 c0ffee"), (await v.posts()).filter((p) => !p.includes("/place "))], [[3], []]);
    await v.key("Escape");
    await tour(v);
    t.is("there when it opens again", (await rows()).map((r) => r[1]), ["false", "true"]);
    await v.stage({ tour: { ...TOUR(), at: 4, drafts: [draft(1, 1, "Before this is accepted, please check: The tie-break relies on None sorting below Some.")] } });
    await v.click("[data-ask='1']");
    await v.sees("asked, on its step", () => stage.posts.filter((p) => p.includes("/comment ")),
      ['bullpen/BP-26/comment {"step":1,"text":"Before this is accepted, please check: The tie-break relies on None sorting below Some."}']);
    await v.sees("said as asked, and listed", () => [document.querySelector("[data-ask='1']").textContent, document.querySelector("[data-ask='1']").disabled,
      [...document.querySelectorAll(".tour-all .tour-draft b")].map((e) => e.textContent)], ["Asked", true, ["Step 1: Which conversation is a coordinator's own"]]);
    t.is("with comments: Send comments, or Accept anyway", await v.run(() => [...document.querySelectorAll(".tour-end .row-b .btn")].map((b) => [b.textContent, b.className])),
      [["Send comments", "btn go"], ["Accept anyway", "btn"]]);
    await v.stage({ answer: { ok: true, running: true, act: "1.9" } });
    await v.click("[data-tour=send]");
    await v.sees("sent with tour --send", () => stage.posts[stage.posts.length - 1], "bullpen/BP-26/send {}");
    await v.sees("its button says so", () => document.querySelector("[data-tour=send]").disabled, true);
    await v.send("done", { act: "1.9", repo: "bullpen", task: "BP-26", action: "send", ok: true, said: "sent 1 comment to BP-26's worker" });
    await v.sees("back to the chat", () => [document.querySelectorAll("#drawer").length, document.getElementById("toast").textContent],
      [0, "sent 1 comment to BP-26's worker"]);
  },

  "Accept at the end asks first, as the page's Accept does, and the tour closes once it's said yes to": async (t) => {
    const v = await tour(await open(t, { tour: { ...TOUR(), at: 4 } }));
    await v.click("[data-tour=accept]");
    t.is("asked, over the tour", [await v.top(), await v.text("#confirm h4"), await v.posts()],
      ["question", "BP-26: Accept and merge into main?", ['bullpen/BP-26/place {"step":4}']]);
    await v.key("Escape");
    t.is("no: the tour's still there", [await v.top(), await v.count("#drawer .tour-end")], ["drawer", 1]);
    await v.click("[data-tour=accept]");
    await v.click("#confirm [data-confirm=yes]");
    await v.sees("accepted", () => [stage.posts[stage.posts.length - 1], document.querySelectorAll("#drawer").length], ["bullpen/BP-26/accept {}", 0]);
  },

  "A tour written before checks opens without them": async (t) => {
    const old = TOUR();
    for (const st of old.steps) delete st.check; // and no check_html: the server makes none from no check
    for (const st of old.steps) delete st.check_html;
    const v = await tour(await open(t, { tour: old }));
    t.is("no amber box", [(await where(v))[0], await v.count(".tour-check")], ["Which conversation is a coordinator's own", 0]);
    await v.key("j", "j", "j");
    t.is("an end with nothing to tick", [(await where(v))[0], await v.count(".tour-checks")], ["That's the whole change", 0]);
  },

  "A stale tour says so and still steps; one being written says so, and a failed one why": async (t) => {
    const v = await tour(await open(t, { tour: { ...TOUR(), state: "stale", why: "the code changed since the tour was written (on c0ffee)" } }));
    t.is("stale", await v.text("#drawer .warnline"), "This tour is of older code: the code changed since the tour was written (on c0ffee).");
    await v.key("j");
    t.is("it steps", (await where(v))[1], "BP-26 · Tour, step 2 of 3");
    const w = await t.open("#bullpen/BP-26", { stage: { tour: { state: "writing", steps: [] } } });
    await w.key("g");
    await w.sees("writing", () => document.querySelector("#drawer.tour .tour-b") && document.querySelector("#drawer.tour .tour-b").textContent,
      " A tour is being written. It opens here once it's written.");
    t.is("nothing to step through, nor posted", [await w.count(".tour-f"), await w.posts()], [0, []]);
    await w.key("Escape");
    t.is("esc", await w.count("#drawer"), 0);
    const again = await t.open("#bullpen/BP-33", { stage: { tour: { ...TOUR(), state: "failed", why: "x" }, answer: { ok: true, running: true, act: "1.9" } } });
    await again.key("g");
    await again.sees("a failed one with an old tour's steps is written again, not stepped through", () => [stage.posts,
      document.querySelector("#drawer .tour-b").textContent, document.querySelectorAll(".tour-f").length],
    [["bullpen/BP-33/tour {}"], " A tour is being written. It opens here once it's written.", 0]);
    const f = await t.open("#bullpen/BP-33", { stage: { tour: { state: "none", steps: [] }, answer: { ok: true, running: true, act: "1.9" } } });
    await f.key("g");
    await f.sees("writing", () => stage.posts, ["bullpen/BP-33/tour {}"]);
    await f.stage({ tour: { state: "failed", why: "its answer isn't a tour", steps: [] } });
    await f.send("done", { act: "1.9", repo: "bullpen", task: "BP-33", action: "tour", ok: true, said: "" });
    await f.sees("failed, and why", () => document.querySelector("#drawer .tour-b").textContent, "Its tour failed: its answer isn't a tour.");
  },

  "A step with more code than fits says so until it's scrolled to its end": async (t) => {
    const many = { change: { files: [...Array(4).keys()].map((i) => ({ path: `f${i}.rs`, added: 30, removed: 0,
      hunks: [{ at: "@@ -1 +1,30 @@", lines: Array(30).fill("+x") }] })) } };
    const v = await tour(await open(t, { stepCode: { 1: many } }));
    await v.sees("said", () => document.querySelector(".tour-more") && [document.querySelector(".tour-more").hidden, document.querySelector(".tour-more").textContent],
      [false, "4 files, 4 hunks in this step: scroll for the rest"]);
    await v.run(() => { const b = document.querySelector("[data-scroll]"); b.scrollTop = b.scrollHeight; });
    await v.sees("scrolled to its end", () => document.querySelector(".tour-more").hidden, true);
    t.is("each file's there", await v.count(".tour-code .code"), 4);
  },

  "On a phone: one column, the code under the note, the buttons at the bottom and 44 px or more, and nothing wider than the phone": async (t) => {
    for (const size of ["phone", "narrow"]) {
      const v = await open(t, {}, { size });
      await v.p.tap("#strip [data-act=tour]");
      await v.sees(`${size}: open`, () => !!document.querySelector("#drawer .tour-f"), true);
      await v.sees(`${size}: its code`, () => document.querySelectorAll(".tour-code .ln").length, 6);
      t.is(`${size}: the code under the note, the buttons at the bottom`, await v.run(() => {
        const note = document.querySelector(".tour-note").getBoundingClientRect(), code = document.querySelector(".tour-code").getBoundingClientRect(),
          foot = document.querySelector(".tour-f").getBoundingClientRect();
        return [code.top >= note.bottom - 1, Math.round(foot.bottom) === innerHeight];
      }), [true, true]);
      t.is(`${size}: sizes to press`, await v.small(".tour-f .btn, .tour-h .btn"), []);
      t.is(`${size}: not wider`, await v.run(() => [document.documentElement.scrollWidth <= innerWidth,
        [...document.querySelectorAll("#drawer *")].filter((e) => !e.closest(".ls") && e.getBoundingClientRect().right > innerWidth + 0.5).map((e) => e.className)]), [true, []]);
      await v.p.tap("[data-tour=next]");
      t.is(`${size}: Next`, (await where(v))[1], "BP-26 · Tour, step 2 of 3");
      await v.p.tap(".tour-marks [data-to='3']");
      await v.p.tap("[data-tour=next]");
      t.is(`${size}: the end's sizes`, await v.small(".tour-end .btn, .tick"), []);
    }
  },
};
