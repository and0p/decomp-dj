// Usage: node --env-file-if-exists=.env scripts/openrouter/balance.mjs
// Reports the OpenRouter account balance (or this key's remaining limit).
const key = process.env.OPENROUTER_API_KEY;
if (!key) { console.error("OPENROUTER_API_KEY is not set"); process.exit(1); }
const headers = { Authorization: `Bearer ${key}` };

const credits = await fetch("https://openrouter.ai/api/v1/credits", { headers });
if (credits.status === 200) {
  const { data } = await credits.json();
  const balance = data.total_credits - data.total_usage;
  console.log(JSON.stringify({ source: "credits", total_credits: data.total_credits, total_usage: data.total_usage, balance }));
} else {
  const body = await credits.json().catch(() => ({}));
  console.log(JSON.stringify({ credits_status: credits.status, error: body?.error?.message ?? null }));
  const keyRes = await fetch("https://openrouter.ai/api/v1/key", { headers });
  const kb = await keyRes.json().catch(() => ({}));
  if (keyRes.status === 200) {
    const d = kb.data;
    console.log(JSON.stringify({ source: "key", label: d.label, limit: d.limit, limit_remaining: d.limit_remaining, usage: d.usage, is_free_tier: d.is_free_tier }));
  } else {
    console.log(JSON.stringify({ key_status: keyRes.status, error: kb?.error?.message ?? null }));
  }
}
