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

function keys(source: Record<string, number>, line: string) {
  Object.keys(source).sort();
  Object.getOwnPropertyNames(source).toSorted();
  line.split(",").sort();
  Array.from(new Set<string>(["b", "a"])).sort();
  const parts = line.split(" ");
  parts.sort();
  const names = Object.keys(source);
  names.filter(Boolean).sort();
  const copies = [...names, "extra"];
  copies.sort();
  ["b", "a"].sort();
  [`${line}-2`, "a"].toSorted();
}

type Direction = "north" | "south";

function strings(names: string[], maybe?: readonly string[], turns?: Direction[], keyed?: `id-${string}`[]) {
  names.sort();
  maybe!.sort();
  maybe?.toSorted();
  turns?.sort();
  keyed?.sort();
}

function sparse(holes: (string | undefined)[], pair: [string, string], list: ReadonlyArray<string> | null) {
  holes.sort();
  pair.sort();
  list?.toSorted();
}

function rowsOf(rows: unknown[], anything: any[]) {
  rows.map((row) => JSON.stringify(row)).sort();
  rows.sort();
  anything.toSorted();
  const lines = [];
  lines.push(JSON.stringify(rows));
  lines.sort();
}

enum Color {
  Red = "red",
  Blue = "blue",
}

function generic<T>(items: T[], colors: Color[], imported: Item[]) {
  items.sort();
  colors.sort();
  imported.toSorted();
}

class Queue {
  sort() {
    return this;
  }
}

function own(queue: Queue, label: string) {
  queue.sort();
  new Queue().sort();
  label.sort();
}

function narrowed(either: number[] | string) {
  if (typeof either !== "string") {
    return either;
  }
  return either.sort();
}

function restOfNames(...names: string[]) {
  names.sort();
}
