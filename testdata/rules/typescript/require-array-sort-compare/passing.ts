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

function samplesOf(samples: Float64Array, wide: BigInt64Array, raw: ArrayBuffer) {
  const ids: Int32Array = new Int32Array([3, 1, 2]);
  const bytes = new Uint8Array(raw);
  ids.sort();
  bytes.toSorted();
  wide.sort();
  return samples.sort();
}

class Frames {
  private readonly held: Uint8Array<ArrayBuffer>;
  private counts = new Uint32Array(4);
  private nullable?: Float32Array;
  constructor(private weights: Float64Array) {}
  order() {
    this.held.sort();
    this.counts.sort();
    this.weights.sort();
  }
}

const lambda = (channel: Uint8ClampedArray, more?: Int16Array) => [channel.sort(), more.sort()];

function derived(bytes: Float64Array, raw: ArrayBuffer, view: unknown) {
  const held = new Uint8Array(raw);
  held.slice(1).sort();
  bytes.map(Math.abs).toSorted();
  bytes.filter(Boolean).slice().sort();
  new Int16Array(raw).toReversed().sort();
  return (view as Holder).data.subarray(1).sort();
}
