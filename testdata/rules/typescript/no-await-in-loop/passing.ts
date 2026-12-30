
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
import { setTimeout as delay } from 'node:timers/promises';
import test from 'node:test';

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
function breathe() {
  return delay(10);
}
async function paced(items, fetchOne) {
  for (const item of items) {
    await fetchOne(item);
    await pause(100);
  }
  while (items.length > 0) {
    await new Promise((done) => setTimeout(done, 5));
  }
  for (const item of items) {
    await breathe();
    await fetchOne(item);
  }
  for (const item of items) {
    await delay(1);
    await fetchOne(item);
  }
}
test('cases', async (t) => {
  for (const item of [1, 2]) {
    await t.test(`case ${item}`, async () => {});
  }
});
