const sorted = [10, 9, 1].sort();
const copy = [3, 2].toSorted();
const unknown = values.sort();
const mixed = Array.from(values).sort();
const wrapped = new Array(count).sort();
const other = Buffer.from(values).sort();
const named = new Float32List(4).sort();
function plain(values: number[], chunks: Uint8Array[]) {
  values.sort();
  chunks.sort();
}
class Scores {
  private held: number[] = [];
  order(samples: string[]) {
    this.held.sort();
    samples.toSorted();
  }
}
function shadow(data: Uint8Array) {
  return (data: number[]) => data.sort();
}
values.slice(1).sort();
Array.from(values).filter(Boolean).toSorted();
