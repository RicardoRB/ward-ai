import { it, test } from 'node:test';
import { strictEqual as same, deepStrictEqual } from 'node:assert';
import check from 'node:assert/strict';
import request from 'supertest';

function verifies(value) {
  same(value, 1);
}

const verifiesThroughAnother = (value) => {
  verifies(value);
};

it('uses the assert of the context', (t) => {
  t.assert.strictEqual(go(), 1);
});

it('expects on a request', async () => {
  await request(app).get('/health').set('accept', 'json').expect(200);
});

test('uses an imported name', () => {
  deepStrictEqual(go(), []);
});

test('uses the default import', () => {
  check.equal(go(), 1);
});

test('calls a function of the file that asserts', () => {
  verifies(go());
});

test('passes a function of the file that asserts', () => {
  [1, 2].forEach(verifiesThroughAnother);
});
