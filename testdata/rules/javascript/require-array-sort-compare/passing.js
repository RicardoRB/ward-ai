const sorted = values.sort((a, b) => a - b);
const named = values.sort(compare);
const text = "values.sort()";
const quoted = `values.sort()`;
// values.sort();
Float32Array.from(values).sort();
new Float64Array(count).sort();
Int32Array.from(values).toSorted();
Uint8Array.of(3, 1, 2).sort();
new BigInt64Array(8).toSorted();

function samplesOf(raw) {
  const ids = new Int32Array([3, 1, 2]);
  const bytes = new Uint8Array(raw);
  const wide = BigUint64Array.of(2n, 1n);
  ids.sort();
  wide.sort();
  return bytes.toSorted();
}

class Frames {
  counts = new Uint32Array(4);
  order() {
    this.counts.sort();
  }
}

function derived(raw, view) {
  const held = new Uint8Array(raw);
  held.slice(1).sort();
  Float32Array.from(view).map(Math.abs).toSorted();
  return view.data.subarray(1).sort();
}

function keys(source, line) {
  Object.keys(source).sort();
  Object.getOwnPropertyNames(source).toSorted();
  line.split(",").sort();
  Array.from(new Set(["b", "a"])).sort();
  const names = Object.keys(source);
  names.filter(Boolean).sort();
  const copies = [...names, "extra"];
  copies.sort();
  ["b", "a"].sort();
  [`${line}-2`, "a"].toSorted();
  const lines = [];
  lines.push(JSON.stringify(source));
  lines.sort();
}

function untyped(values) {
  values.sort();
  const list = [...values];
  list.sort();
  Array.from(values).filter(Boolean).toSorted();
  values.slice(1).sort();
  new Array(3).sort();
  Buffer.from(values).sort();
}

class Queue {
  sort() {
    return this;
  }
}
new Queue().sort();
