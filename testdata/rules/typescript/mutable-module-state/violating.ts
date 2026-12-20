let active = 0;

export function start(): void {
  active += 1;
}

let cache: string | undefined;

export const reset = (): void => {
  cache = undefined;
};

let current = 'a';

export class Holder {
  public set(value: string): void {
    current = value;
  }
}

export const read = (): number => active + (cache ?? '').length + current.length;
