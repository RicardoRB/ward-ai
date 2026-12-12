/** Adds the values. */
export function total(values: number[]): number {
  return values.reduce((a, b) => a + b, 0);
}

function helper(): void {}

export class Cart {
  /** Adds the item. */
  add(item: string): void {}

  private drop(): void {}
  protected keep(): void {}
  #hidden(): void {}
  override toString(): string {
    return 'cart';
  }
  constructor() {}
}

class Local {
  run(): void {}
}

export interface Store {
  /** Saves it. */
  save(): void;
}

// export function skipped() {}
export const text = 'export function skipped() {}';
