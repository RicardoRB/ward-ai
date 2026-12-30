
value! ?? fallback;
const x = object.name! ?? 'none';
let assigned: string;
assigned = read();
assigned! ?? '';
let valued: string = read();
valued! ?? '';
let definite!: string;
definite! ?? '';
let optional: string | undefined;
optional! ?? '';
let late: string;
const readLate = () => late! ?? '';
late = read();
type Maybe = string | undefined;
let open: Maybe;
open! ?? "";
let both: string;
if (ready) both = "a";
else both = "b";
both! ?? "";
let set: string;
set = "a";
set! ?? "";
export function everyWay(flag: boolean, kind: number): string {
  let chosen: string;
  if (flag) {
    chosen = 'a';
  } else {
    chosen = 'b';
  }
  return chosen! ?? '';
}
export function everyClause(kind: number): string {
  let picked: string;
  switch (kind) {
    case 1:
      picked = 'a';
      break;
    case 2:
    default:
      picked = 'b';
  }
  return picked! ?? '';
}
export function everyEnd(load: () => string): string {
  let held: string;
  try {
    held = load();
  } finally {
    console.info('done');
  }
  return held! ?? '';
}
let noted = 'n';
noted! /* why */ ?? '';
