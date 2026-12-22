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
