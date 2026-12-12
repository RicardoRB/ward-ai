const ok = Response.json({ ok: true });
const plain = new Response("done");
const text = new Response(String(1));
// new Response(JSON.stringify({ ok: true }));
const source = "new Response(JSON.stringify({ ok: true }))";
