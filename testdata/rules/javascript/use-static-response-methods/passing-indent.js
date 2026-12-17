const doc = new Response(JSON.stringify({ ok: true }, null, 2));
const picked = new Response(JSON.stringify({ ok: true }, ["ok"]));
