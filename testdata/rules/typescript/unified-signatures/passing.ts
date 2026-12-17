export function parse(value: string): number;
export function parse(value: string, radix: number): bigint;
export function parse(value: string, radix?: number): number | bigint {
  return radix ? BigInt(value) : Number(value);
}

export function pick(first: string, second: number): string;
export function pick(first: number, second: string): string;
export function pick(first: string | number, second: string | number): string {
  return `${first}${second}`;
}

export function wrap<T>(value: T): T[];
export function wrap<U>(value: U, again: U): U[];
export function wrap(value: unknown, again?: unknown): unknown[] {
  return again === undefined ? [value] : [value, again];
}

export function same(value: string): string {
  return value;
}

// export function format(value: string): string; written in a comment
export const text = 'export function format(value: number): string;';
