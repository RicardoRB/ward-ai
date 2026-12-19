export function total(values: number[]): number {
  let count = values.length;
  count += 1;
  let late;
  if (values.length) {
    late = 1;
  }
  return count + (late ?? 0);
}

let stored: string | undefined;
export const store = (value: string) => {
  stored = value;
};
export const read = () => stored;

export class Failure {
  static describe() {
    let assigned: string | undefined;
    const set = (value: string) => {
      assigned = value;
    };
    set('x');
    return assigned;
  }
}
export function sum(items: number[]): number {
  let total = 0;
  for (let i = 0, len = items.length; i < len; i++) {
    total += items[i];
  }
  let file: string[] = [];
  file = file.concat(items.map(String));
  return total + file.length;
}
