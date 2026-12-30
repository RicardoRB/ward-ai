const sorted = [10, 9, 1].sort();
const copy = [3, 2].toSorted();
function plain(values: number[], wide: Array<number>, when: Date[], mixed: (string | number)[]) {
  values.sort();
  wide.toSorted();
  when.sort();
  mixed.sort();
}

class Scores {
  private held: number[] = [];
  order(totals: readonly bigint[], maybe?: number[]) {
    this.held.sort();
    totals.toSorted();
    maybe!.sort();
    maybe?.sort();
  }
}

class Entry {
  constructor(public id: number) {}
}

interface Row {
  id: number;
}

function records(entries: Entry[], rows: ReadonlyArray<Row>, pairs: [number, string][], flags: boolean[]) {
  entries.sort();
  rows.toSorted();
  pairs.sort();
  flags.sort();
}

type Id = number;

function aliased(ids: Id[], tuple: [string, number], points: { x: number }[], hooks: (() => void)[]) {
  ids.sort();
  tuple.sort();
  points.sort();
  hooks.sort();
}

const limits = new Array<number>(3);
limits.sort();
const lengths = ["a", "bb"].map((word) => word.length as number);
lengths.sort();

declare const seed: number;
[seed, 1].sort();

function rest(...ids: number[]) {
  ids.sort();
}
