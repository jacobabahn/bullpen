// The message Claude Code suggests, in the message box: when it shows, what takes it, what
// puts it away, and that nothing is sent or changed by it.
"use strict";

const TEXT = "fix the summary and run ready again";
const LONG = "write the missing checks for the composer, then run the whole suite again";
/** What the box shows: the suggestion over it, its button, its placeholder, its words. */
const BOX = () => {
  const ta = document.getElementById("say"), over = document.getElementById("suggest"), shows = (el) => el.getClientRects().length > 0;
  return [shows(over) ? over.textContent : "", shows(document.getElementById("take")), ta.placeholder, ta.value];
};
const PLAIN = [["", false, "Message BP-26's worker", ""], [TEXT, true, "", ""]];
async function suggested(t, { hash = "#bullpen/BP-26", text = TEXT, ...opt } = {}) {
  const v = await t.open(hash, opt);
  await v.send("suggestion", text);
  await v.sees("it shows", () => document.getElementById("suggest").textContent, text);
  return v;
}
const said = (v) => v.text("#suggested");

// Each rule, and its check.
module.exports = {
  "A suggestion shows in the empty box in place of the placeholder, and goes with its null; the box keeps its label": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    t.is("before", await v.run(BOX), PLAIN[0]);
    await v.send("suggestion", TEXT);
    await v.sees("shown", BOX, PLAIN[1]);
    t.is("its label", await v.run(() => document.getElementById("say").getAttribute("aria-label")), "Message BP-26's worker");
    t.is("too faint", await v.faint("#composer"), []);
    await v.send("suggestion", null);
    await v.sees("gone", BOX, PLAIN[0]);
  },

  "It shows in a coordinator's chat, in a reviewer's and beside >_, and stays when the view changes": async (t) => {
    for (const hash of ["#bullpen/c4", "#bullpen/BP-26/reviewer", "#bullpen/BP-26/term"]) await suggested(t, { hash });
    const v = await suggested(t);
    await v.go("#bullpen/BP-26/term");
    await v.sees("beside >_", () => document.getElementById("suggest").textContent, TEXT);
  },

  "Tab, and →, put it in the box to edit, the cursor at its end, and send nothing; Enter then sends it": async (t) => {
    for (const key of ["Tab", "ArrowRight"]) {
      const v = await suggested(t);
      await v.focus("#say");
      await v.key(key);
      t.is(`${key}: in the box`, await v.run(BOX), ["", false, "Message BP-26's worker", TEXT]);
      t.is(`${key}: the keyboard`, [await v.at(), await v.run(() => document.getElementById("say").selectionStart)], ["say", TEXT.length]);
      t.is(`${key}: sent`, await v.posts(), []);
      await v.type(" please");
      await v.key("Enter");
      await v.sees(`${key}: Enter sends`, () => stage.posts, [`bullpen/BP-26/tell ${JSON.stringify({ text: `${TEXT} please` })}`]);
    }
  },

  "Enter in the empty box does nothing, and Send is off, with a suggestion there": async (t) => {
    const v = await suggested(t);
    await v.focus("#say");
    await v.key("Enter");
    await v.settle();
    t.is("after Enter", [await v.posts(), await v.run(BOX), await v.run(() => document.getElementById("send").disabled)], [[], PLAIN[1], true]);
  },

  "Shift+Tab leaves the box, and so does a Tab once it has words": async (t) => {
    const v = await suggested(t);
    await v.focus("#say");
    await v.key("Shift+Tab");
    t.is("after Shift+Tab", [await v.at() === "say", (await v.run(BOX))[3]], [false, ""]);
    await v.focus("#say");
    await v.key("Tab", "Tab");
    t.is("after a second Tab", [await v.at(), (await v.run(BOX))[3]], ["send", TEXT]);
  },

  "A Tab with ctrl, alt or ⌘ takes nothing, and a held one only once": async (t) => {
    const v = await suggested(t);
    await v.focus("#say");
    const press = (more) => v.run((m) => !document.getElementById("say").dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", bubbles: true, cancelable: true, ...m })), more);
    for (const held of ["ctrlKey", "altKey", "metaKey"]) t.is(held, [await press({ [held]: true }), (await v.run(BOX))[3]], [false, ""]);
    t.is("while composing", [await press({ isComposing: true }), (await v.run(BOX))[3]], [false, ""]);
    await v.p.keyboard.down("Tab");
    await v.p.keyboard.down("Tab"); // held: it repeats
    t.is("held", [await v.at(), (await v.run(BOX))[3]], ["say", TEXT]);
    await v.p.keyboard.up("Tab");
    await v.key("Tab");
    t.is("the next", await v.at(), "send");
  },

  "Esc puts it away, then leaves the box; Tab then moves on; another suggestion shows, and the same one once it has gone": async (t) => {
    const v = await suggested(t);
    await v.focus("#say");
    await v.key("Escape");
    t.is("away", [await v.run(BOX), await v.at()], [PLAIN[0], "say"]);
    await v.send("suggestion", TEXT);
    await v.settle();
    t.is("the same, heard again", await v.run(BOX), PLAIN[0]);
    await v.key("Tab");
    t.is("Tab", [await v.at() === "say", (await v.run(BOX))[3]], [false, ""]);
    await v.focus("#say");
    await v.key("Escape");
    t.is("Esc leaves", await v.at(), "page");
    await v.send("suggestion", "another");
    await v.sees("another", () => document.getElementById("suggest").textContent, "another");
    await v.focus("#say");
    await v.key("Escape");
    await v.send("suggestion", null);
    await v.send("suggestion", "another");
    await v.sees("the same, after its null", () => document.getElementById("suggest").hidden, false);
  },

  "One that comes, changes or goes while the person types touches nothing typed, and shows once the box is empty": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.focus("#say");
    await v.type("my ow");
    for (const s of [TEXT, "another", null, TEXT]) {
      await v.send("suggestion", s);
      await v.settle();
      t.is(`after ${s}`, (await v.run(BOX)).slice(0, 2).concat((await v.run(BOX))[3]), ["", false, "my ow"]);
    }
    await v.type("n");
    t.is("typed on", (await v.run(BOX))[3], "my own");
    await v.key("ControlOrMeta+a", "Backspace");
    await v.sees("emptied", BOX, PLAIN[1]);
  },

  "Another chat never shows it, and one heard late for the chat before is let go": async (t) => {
    const v = await suggested(t);
    await v.stage({ holding: "chat" }); // the stream of the chat before stays open while this one is read
    await v.run(() => { location.hash = "#bullpen/BP-33"; });
    await v.sees("the other chat", () => shown, "bullpen/BP-33/worker");
    t.is("its box", (await v.run(BOX)).slice(0, 2), ["", false]);
    await v.send("suggestion", "for BP-26");
    await v.settle();
    t.is("heard late", (await v.run(BOX)).slice(0, 2), ["", false]);
  },

  "A sent message puts it away at once, until the pane's has gone": async (t) => {
    const v = await suggested(t);
    await v.focus("#say");
    await v.key("Tab", "Enter");
    await v.sees("sent", () => [stage.posts.length, document.getElementById("say").value, document.getElementById("suggest").hidden], [1, "", true]);
    await v.send("suggestion", null);
    await v.send("suggestion", TEXT);
    await v.sees("the next turn's", BOX, PLAIN[1]);
  },

  "It isn't shown over a prompt, nor while the box asks what to do instead, or is off": async (t) => {
    const v = await suggested(t);
    await v.send("prompt", { who: "worker", id: "p1", question: "Proceed?", asked: [], options: [{ key: "1", label: "Yes" }] });
    await v.sees("at a prompt", () => document.getElementById("suggest").hidden, true);
    await v.send("prompt", null);
    await v.sees("the prompt gone", () => document.getElementById("suggest").hidden, false);
    await v.run(() => { lanes.main.instead = true; drawDockAgain(lanes.main); });
    t.is("instead", (await v.run(BOX)).slice(0, 3), ["", false, "Tell it what to do instead"]);
    const off = await t.open("#bullpen/BP-30");
    await off.send("suggestion", TEXT);
    await off.settle();
    t.is("closed", (await off.run(BOX)).slice(0, 2), ["", false]);
  },

  "A screen reader hears it once, politely": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    t.is("the region", await v.run(() => { const e = document.getElementById("suggested"); return [e.getAttribute("role"), e.getAttribute("aria-live"), e.textContent]; }), ["status", "polite", ""]);
    await v.run(() => { window.told = []; new MutationObserver(() => told.push(document.getElementById("suggested").textContent)).observe(document.getElementById("suggested"), { childList: true }); });
    await v.send("suggestion", TEXT);
    await v.sees("said", () => document.getElementById("suggested").textContent, `Suggested message: ${TEXT}. Tab takes it, Escape puts it away.`);
    await v.focus("#say");
    await v.type("x");
    await v.key("Backspace");
    await v.run(() => drawDockAgain(false));
    await v.send("suggestion", TEXT);
    await v.settle();
    t.is("how often", (await v.run(() => told)).length, 1);
    t.is("the rest is hidden from it", await v.run(() => document.getElementById("suggest").getAttribute("aria-hidden")), "true");
    await v.send("suggestion", null);
    await v.sees("gone", () => document.getElementById("suggested").textContent, "");
  },

  "A long one is whole, in the box: nothing scrolls sideways, and a chat at its end stays there": async (t) => {
    for (const size of ["wide", "small", "phone", "narrow"]) {
      const v = await t.open("#bullpen/BP-26", { size });
      await v.send("suggestion", LONG);
      await v.sees(`${size}: shown`, () => document.getElementById("suggest").textContent, LONG);
      t.is(`${size}: whole`, await v.run(() => {
        const o = document.getElementById("suggest"), r = o.getBoundingClientRect(), box = document.getElementById("composer").getBoundingClientRect(), ta = document.getElementById("say").getBoundingClientRect();
        return [o.scrollWidth <= o.clientWidth, r.top >= box.top && r.bottom <= box.bottom && r.right <= box.right, Math.abs(ta.height - r.height) < 1];
      }), [true, true, true]);
      t.is(`${size}: sideways`, await v.sideways(), []);
      t.is(`${size}: at its end`, await v.atEnd(), true);
    }
  },

  "On a phone a button of 44 px or more fills the box and sends nothing; a press on the words is the box's": async (t) => {
    for (const size of ["phone", "narrow"]) {
      const v = await suggested(t, { size });
      t.is(`${size}: small`, await v.small("#take"), []);
      t.is(`${size}: covered`, await v.covered("#take"), []);
      t.is(`${size}: under a finger on the words`, await v.run(() => {
        const r = document.getElementById("suggest").getBoundingClientRect();
        return document.elementFromPoint(r.left + 20, r.top + r.height / 2).id;
      }), "say");
      await v.p.tap("#take");
      await v.sees(`${size}: filled`, BOX, ["", false, "Message BP-26's worker", TEXT]);
      t.is(`${size}: the keyboard, sent`, [await v.at(), await v.posts()], ["say", []]);
      await v.sees(`${size}: Send`, () => document.getElementById("send").disabled, false);
    }
  },
};
