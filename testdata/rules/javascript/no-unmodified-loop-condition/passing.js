export function count(limit) {
  let total = 0;
  while (total < limit) {
    total++;
  }
  return total;
}

export function drain(queue) {
  while (queue.length > 0) {
    queue.pop();
  }
}

export function walk(start, end) {
  for (let position = start; position < end; position += 2) {
    console.log(position);
  }
}

// while (found) {} in a comment
export const text = 'while (found) {}';

function kind(id) { return id; }
function next(id) { return id; }
export function follow(start) {
  let id = start;
  while (kind(id) === 'x') id = next(id);
  return id;
}
export function byParam(id) {
  while (kind(id) === "x") id = next(id);
  return id;
}
export function* delegate(ready) {
  while (!(yield* ready)) yield 1;
  while (yield ready) {}
  while ((yield* ready) === false) {}
  let go = true;
  while (go && (yield)) {}
  for (; yield go; ) {}
  do {} while (!(yield));
}
