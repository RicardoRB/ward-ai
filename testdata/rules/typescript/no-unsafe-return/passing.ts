





























declare const w: number;
function g(): number {
  return w;
}

declare const a: any;
function h(): any {
  return a;
}





type Json = any;
async function i(): Promise<Json> {
  return a;
}
const j: () => any = () => {
  return a;
};


























function open<T>(): T extends string ? any : string {
  return a;
}
function read<T>(): T["value"] {
  return a;
}












const loose = list.map<any>((n) => {
  return a;
});



const kept = list.filter((n) => {
  return a;
});

// with `strictBindCallApply` on, what `apply` gives is not known
declare function join(a: string): string;
function joined(): string {
  return join.apply(null, ['a']);
}
