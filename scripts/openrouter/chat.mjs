// Usage: [PROMPT="..."] node --env-file-if-exists=.env scripts/openrouter/chat.mjs [model]
// Sends one short chat request through the OpenRouter SDK and prints the
// model that served it plus the cost reported in the response.
import { OpenRouter } from "@openrouter/sdk";
import { HTTPClient } from "@openrouter/sdk/lib/http.js";

const key = process.env.OPENROUTER_API_KEY;
if (!key) { console.error("OPENROUTER_API_KEY is not set"); process.exit(1); }
const model = process.argv[2] ?? "openrouter/auto";

// Log only the max_tokens field of outgoing request bodies (never headers).
// DRY_RUN=1 prints it and stops without sending anything.
const dryRun = process.env.DRY_RUN === "1";
const fetcher = async (input, init) => {
  const req = input instanceof Request ? input : new Request(input, init);
  const body = await req.clone().text().catch(() => "");
  try { console.error("request max_tokens:", JSON.parse(body).max_tokens); } catch {}
  if (dryRun) { console.error("dry run: not sent"); process.exit(0); }
  return fetch(req);
};

const client = new OpenRouter({ apiKey: key, httpClient: new HTTPClient({ fetcher }) });
try {
  const res = await client.chat.send({
    chatRequest: {
      model,
      messages: [{ role: "user", content: process.env.PROMPT ?? "In one line, what is an N64 ROM decompilation project?" }],
      maxTokens: 300,
    },
  });
  console.log(JSON.stringify({
    model: res.model,
    provider: res.provider,
    reply: res.choices?.[0]?.message?.content,
    finish_reason: res.choices?.[0]?.finishReason ?? res.choices?.[0]?.finish_reason,
    usage: res.usage,
  }, null, 2));
} catch (e) {
  const body = e?.body ?? e?.data ?? e?.rawResponse ?? null;
  let parsed = null;
  try { parsed = typeof body === "string" ? JSON.parse(body) : body; } catch {}
  console.error("status:", e?.statusCode ?? e?.status);
  console.error(JSON.stringify(parsed ?? { message: e?.message }, null, 2));
  process.exit(1);
}
