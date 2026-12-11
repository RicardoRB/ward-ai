
async function run(items, fetchOne) {
  const all = await Promise.all(items.map((item) => fetchOne(item)));
  for await (const chunk of items) {
    all.push(chunk);
  }
  for (const item of await fetchOne(items)) {
    all.push(item);
  }
  for (let j = await fetchOne(0); j < 3; j += 1) {
    all.push(j);
  }
  for (const item of items) {
    const later = async () => await fetchOne(item);
    all.push(later);
  }
  // for (const x of y) { await z; }
  const text = 'while (true) { await nope(); }';
  return [all, text];
}
