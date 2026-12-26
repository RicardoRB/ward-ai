declare const input: string;
declare function keep(value: number): number;

export const first = input as unknown as number;

export const second = keep(<number><unknown>input);

export function third(value: object): string[] {
  return value as unknown as string[];
}
