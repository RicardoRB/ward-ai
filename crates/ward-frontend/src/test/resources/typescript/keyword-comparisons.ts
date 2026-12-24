declare const key: unique symbol;

export function scan(never: number[], unknown: number[], keyof: number) {
  for (let i = 0; i < never.length; i++) {
    if (i <= unknown[0] && i < keyof) {
      return new Map<never, unknown>();
    }
  }
  return never.length > 0 ? key : undefined;
}
