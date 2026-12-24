export type Columns = [string: string, number?: number, ...symbol: symbol[]];

export type Kinds = [
  /** the first one */
  never: never,
  unknown: unknown,
  keyof: keyof Columns,
  unique: readonly string[],
];
