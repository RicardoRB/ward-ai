declare const input: string;
declare const raw: unknown;

export const first = input as unknown;

export const second = raw as string;

export const third = ['a', 'b'] as const;

export const fourth = (input as unknown) === undefined;

// input as unknown as number
export const fifth = 'input as unknown as number';
