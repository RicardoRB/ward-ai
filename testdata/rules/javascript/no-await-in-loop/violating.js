
async function run(items, fetchOne) {
  const out = [];
  for (const item of items) {
    out.push(await fetchOne(item));
  }
  let i = 0;
  while (i < items.length) {
    await fetchOne(items[i]);
    i += 1;
  }
  for (let j = 0; j < 3; j += 1) {
    const r = await fetchOne(j);
    out.push(r);
  }
  do {
    await fetchOne(0);
  } while (false);
  return out;
}
