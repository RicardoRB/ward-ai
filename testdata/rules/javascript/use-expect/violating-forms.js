import { it } from 'node:test';
import { strictEqual } from 'node:path';

function prepares(value) {
  log(value);
  prepares(value);
}

it('calls a function of the file that asserts nothing', () => {
  prepares(go());
});

it('calls a function of another module', () => {
  strictEqual(go(), 1);
});

it('reads a property called expect', () => {
  const wanted = options.expect;
  go(wanted);
});

it('calls a member whose name only starts so', () => {
  report.assertions(go());
});
