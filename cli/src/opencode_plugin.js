// bullpen's plugin for OpenCode, written by bullpen (docs/opencode.md): it runs bullpen's hooks as a turn starts and ends.
import { spawn } from "node:child_process";

const HOOKS = __HOOKS__;

const run = (command, input) =>
  new Promise((resolve) => {
    let out = "";
    const p = spawn("/bin/sh", ["-c", command], { stdio: ["pipe", "pipe", "ignore"] });
    p.stdout.on("data", (b) => (out += b));
    p.on("error", () => resolve(""));
    p.on("close", () => resolve(out));
    p.stdin.on("error", () => {});
    p.stdin.end(JSON.stringify(input));
  });

const lastReply = (messages) => {
  const last = [...(messages || [])].reverse().find((m) => m.type === "assistant");
  const text = (last?.content || []).filter((c) => c.type === "text").map((c) => c.text);
  return { said: text.join("\n"), finish: last?.finish || "" };
};

export default {
  id: "bullpen",
  setup: async (ctx) => {
    const roots = new Map();
    const sent = new Map();
    const isRoot = async (sessionID) => {
      if (!roots.has(sessionID)) {
        const info = await ctx.session.get({ sessionID }).catch(() => undefined);
        roots.set(sessionID, !info?.parentID);
      }
      return roots.get(sessionID);
    };
    await ctx.session.hook("prompt", async (d) => {
      if (sent.get(d.sessionID) !== d.prompt?.text) sent.delete(d.sessionID);
    });
    await ctx.session.hook("experimental.idle", async (d) => {
      if (!(await isRoot(d.sessionID))) return;
      const messages = await ctx.session.context({ sessionID: d.sessionID }).catch(() => []);
      const input = {
        agent: "opencode",
        sessionID: d.sessionID,
        background: d.background || [],
        continued: sent.has(d.sessionID),
        ...lastReply(messages),
      };
      for (const hook of Object.values(HOOKS)) {
        if (!hook.idle) continue;
        let answer = {};
        try {
          answer = JSON.parse(await run(hook.idle, input));
        } catch {}
        if (answer?.decision === "continue" && answer.reason && !sent.has(d.sessionID)) {
          sent.set(d.sessionID, answer.reason);
          await ctx.session.prompt({ sessionID: d.sessionID, text: answer.reason }).catch(() => {});
        }
      }
    });
    (async () => {
      for await (const ev of ctx.event.subscribe({ types: ["session.execution.started"] })) {
        const sessionID = ev.data?.sessionID;
        if (!sessionID || !(await isRoot(sessionID))) continue;
        for (const hook of Object.values(HOOKS)) {
          if (hook.turn) run(hook.turn, { agent: "opencode", sessionID });
        }
      }
    })().catch(() => {});
  },
};
