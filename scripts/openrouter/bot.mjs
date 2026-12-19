// A P2 opponent bot for WWF No Mercy, driven by an OpenRouter model through dj's MCP server.
//
// Usage:
//   node --env-file-if-exists=.env scripts/openrouter/bot.mjs [options]
//     --project DIR     dj project (default: the No Mercy project in aki_n64_decomp)
//     --from ID         segment or draft to start from (default: the "Neutral" singles hub)
//     --decisions N     how many decisions to make (default 12)
//     --model ID        OpenRouter model (default openai/gpt-6-luna; openrouter/free is $0)
//     --port N          which controller the bot holds (default 2)
//     --verbose         print raw MCP results
//     --discard         delete the draft at the end instead of keeping it
//     --screenshot FILE write the final frame as PNG
//
// Each decision: read both wrestlers' state from RAM, ask the model for buttons and a
// duration in game ticks, press them on the bot's port, repeat. Everything played lands in a
// dj draft under .local/drafts/, which the GUI shows as an unsaved segment.
import { OpenRouter } from "@openrouter/sdk";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { fileURLToPath } from "node:url";
import path from "node:path";
import fs from "node:fs";

const args = Object.fromEntries(process.argv.slice(2).map((a, i, all) =>
  a.startsWith("--") ? [a.slice(2), all[i + 1]?.startsWith("--") || all[i + 1] === undefined ? true : all[i + 1]] : null).filter(Boolean));
const PROJECT = args.project ?? "/Users/andrew/Source/aki_n64_decomp/dj/nomercy";
const FROM = args.from ?? "d502c1db-3685-409d-a668-1db462f42f6d"; // "Neutral": both standing mid-ring, apart
const DECISIONS = Number(args.decisions ?? 12);
const MODEL = args.model ?? "openai/gpt-6-luna";
const PORT = Number(args.port ?? 2);
const VERBOSE = !!args.verbose;
const here = path.dirname(fileURLToPath(import.meta.url));
const DJ = args.dj ?? path.resolve(here, "../../target/release/dj");

const key = process.env.OPENROUTER_API_KEY;
if (!key) { console.error("OPENROUTER_API_KEY is not set"); process.exit(1); }
const llm = new OpenRouter({ apiKey: key });

// Wrestler records: g_wrestlers at 0x80159990, 856 (0x358) bytes each (aki_n64_decomp/_re_docs).
const W = [0x159990, 0x159ce8, 0x15a040, 0x15a398];
const hex = (n) => "0x" + n.toString(16);
const fields = (base, p) => ({
  [`${p}_state`]: `s32(RAM:${hex(base + 0x14)})`,
  [`${p}_health`]: `s16(RAM:${hex(base + 0xaa)})`,
  [`${p}_spirit`]: `s16(RAM:${hex(base + 0xae)})`,
  [`${p}_location`]: `u16(RAM:${hex(base + 0x82)})`,
  [`${p}_x`]: `f32(RAM:${hex(base + 0xfc)})`,
  [`${p}_z`]: `f32(RAM:${hex(base + 0x104)})`,
});
const me = PORT - 1, opp = me === 0 ? 1 : 0;
const WATCH = { ...fields(W[me], "me"), ...fields(W[opp], "opp") };

const STATES = { 0: "PreBell", 1: "Standing", 3: "Running", 4: "RopeRebound", 5: "HitByRunner", 0x0a: "TurnbucklePerch",
  0x18: "CornerSlump", 0x1b: "Taunt", 0x1c: "CornerTaunt", 0x30: "Settle", 0x31: "Down", 0x32: "Dazed", 0x33: "OffBalance",
  0x35: "KnockedBack", 0x4c: "Block", 0x4d: "Block" };
// Prefer the generated state graph's names (aki_n64_decomp/_re_docs) when it is beside the project.
try {
  const graph = fs.readFileSync(path.resolve(PROJECT, "../../_re_docs/individual_games/wwf_no_mercy/state_graph.md"), "utf8");
  for (const m of graph.matchAll(/^### 0x([0-9A-Fa-f]+) (\S+)/gm)) STATES[parseInt(m[1], 16)] = m[2];
} catch {}
const stateName = (s) => STATES[s] ?? `state_${hex(s)}`;

const BUTTONS = ["A", "B", "Z", "L", "R", "C Up", "C Down", "C Left", "C Right", "UP", "DOWN", "LEFT", "RIGHT"];
const GUIDE = `You control player ${PORT} (${PORT === 2 ? "Steve Austin" : "The Rock"}) in WWF No Mercy (N64) against player ${opp + 1}, who is standing still.
Controls (press for a number of game ticks; a tick is one logic frame, about 1/30 s):
- D-pad UP/DOWN/LEFT/RIGHT: walk. The ring is x,z in about [-280, 280]; walk toward the opponent's x,z to close distance. Grapple range is within ~60 units.
- A: grapple when close (tap ~4 ticks = weak grapple, hold ~16 ticks = strong grapple). While grappling, press A/B/C with a d-pad direction to pick a move.
- B: strike (tap). B + d-pad direction picks a different strike. Hold B ~16 ticks for a strong strike.
- C Down held + direction: run (into the ropes rebounds). B while running: running strike.
- R: block. L: evade/counter. Z: block/dodge. Stick taunt is not available.
- C Up near the opponent: pick them up when down / special grapple when spirit is 100 (SPECIAL).
In a lock-up (your state LockupAttacker): you MUST pick a move within a few ticks or it breaks. Press A or B for ~4 ticks, alone or with ONE d-pad direction (each combination is a different move; strong grapples give stronger moves). C Down = Irish whip into the ropes, C Up = shove, L = switch to the opponent's back. GrappleAttempt means the grapple is starting: wait 2-4 ticks.
As LockupDefender: tap A or B to try a reversal, or wait.
When the opponent is Down (lying on the mat): walk next to them, then A = pick up, A + direction = ground move, B = stomp, C Up = pin attempt.
Goal: fight well and vary what you do: close in, strike, grapple weak and strong, whip with C Down in a grapple, run, taunt (do NOT taunt). Prefer attacks when the opponent is Standing and in range; when the opponent is Down, walk to them and press A or C Up to pick up / pin.
Reply with ONLY a JSON object, no markdown: {"buttons": ["A","RIGHT"], "ticks": 8, "why": "short reason"}.
buttons: 1-3 names from ${JSON.stringify(BUTTONS)}, or [] to wait. ticks: 2-30.`;

const mcp = new Client({ name: "nomercy-bot", version: "0.1" });
await mcp.connect(new StdioClientTransport({ command: DJ, args: ["-C", PROJECT, "mcp"], stderr: "pipe" }));

const call = async (name, a = {}) => {
  const r = await mcp.callTool({ name, arguments: a });
  const text = r.content?.filter((c) => c.type === "text").map((c) => c.text).join("\n") ?? "";
  if (VERBOSE) console.error(`[${name}]`, JSON.stringify(a), "->", text.slice(0, 600));
  if (r.isError) throw new Error(`${name}: ${text}`);
  try { return JSON.parse(text); } catch { return { text }; }
};

let totalCost = 0, totalTokens = 0;
const history = [];
const opened = await call("open_session", { from: FROM, title: `P${PORT} bot (${MODEL})` });
const session = opened.session ?? opened.id;
console.log(`session ${session} draft ${opened.draft} from ${FROM} at frame ${opened.frame}`);

let v = await call("values", { session, watch: WATCH });
let values = v.values ?? v;
for (let i = 0; i < DECISIONS; i++) {
  const obs = {
    me: { state: stateName(values.me_state), health: values.me_health, spirit: values.me_spirit, in_ring: values.me_location === 1,
      x: Math.round(values.me_x), z: Math.round(values.me_z)},
    opp: { state: stateName(values.opp_state), health: values.opp_health, spirit: values.opp_spirit, in_ring: values.opp_location === 1,
      x: Math.round(values.opp_x), z: Math.round(values.opp_z) },
    distance: Math.round(Math.hypot(values.me_x - values.opp_x, values.me_z - values.opp_z)),
  };
  const messages = [
    { role: "system", content: GUIDE },
    ...history.slice(-6),
    { role: "user", content: `Situation: ${JSON.stringify(obs)}\nDecision ${i + 1} of ${DECISIONS}. JSON only.` },
  ];
  const res = await llm.chat.send({ chatRequest: { model: MODEL, messages, maxTokens: 300, temperature: 0.8 } });
  const reply = res.choices?.[0]?.message?.content ?? "";
  totalCost += res.usage?.cost ?? 0; totalTokens += res.usage?.totalTokens ?? 0;
  let d;
  try { d = JSON.parse(reply.match(/\{[\s\S]*\}/)?.[0] ?? "{}"); } catch { d = {}; }
  if (!Array.isArray(d.buttons)) console.error(`#${i + 1} unparsed reply: ${JSON.stringify(reply.slice(0, 200))}`);
  const buttons = (Array.isArray(d.buttons) ? d.buttons : []).filter((b) => BUTTONS.includes(b)).slice(0, 3);
  const ticks = Math.min(30, Math.max(2, Number(d.ticks) || 8));
  const press = buttons.map((b) => `P${PORT} ${b}`);

  const r = await call("step", { session, press, until: `tick >= ${ticks}`, max_frames: ticks * 4 + 8, watch: WATCH });
  values = r.values ?? values;
  const cov = r.new_coverage?.instructions ?? 0;
  console.log(`#${i + 1} f${r.frame} ${buttons.join("+") || "(wait)"} x${ticks}t | ${d.why ?? ""} | me ${obs.me.state} hp${obs.me.health} sp${obs.me.spirit} | opp ${obs.opp.state} hp${obs.opp.health} | dist ${obs.distance}${cov ? ` | +${cov} new instr in ${(r.new_coverage.in ?? []).slice(0, 3).join(", ")}` : ""} | ${res.model}`);
  history.push({ role: "user", content: `Situation: ${JSON.stringify(obs)}` }, { role: "assistant", content: JSON.stringify({ buttons, ticks, why: d.why }) });
}

if (typeof args.screenshot === "string") {
  const shot = await mcp.callTool({ name: "screenshot", arguments: { session } });
  const img = shot.content?.find((c) => c.type === "image");
  if (img) { fs.writeFileSync(args.screenshot, Buffer.from(img.data, "base64")); console.log(`screenshot -> ${args.screenshot}`); }
}
const closed = await call("close_session", { session, keep: !args.discard });
console.log(JSON.stringify({ draft: opened.draft, kept: !args.discard, end_frame: closed.frame ?? null, model: MODEL, decisions: DECISIONS, total_tokens: totalTokens, total_cost_usd: Number(totalCost.toFixed(6)) }));
await mcp.close();
