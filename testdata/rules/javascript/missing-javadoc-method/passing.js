/** Adds the values. */
export function total(values) {
  return values.reduce((a, b) => a + b, 0);
}

function helper() {}

export class Cart {
  /** Adds the item. */
  add(item) {}

  #hidden() {}
  /** Names it. */
  toString() {
    return 'cart';
  }
  constructor() {}
}

class Local {
  run() {}
}

// export function skipped() {}
export const text = 'export function skipped() {}';
