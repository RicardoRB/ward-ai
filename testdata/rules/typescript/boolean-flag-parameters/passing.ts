export function open(path: string, create: boolean): string {
  return `${path}${create}`;
}

export function mix(options: { create: boolean; truncate: boolean }): boolean {
  return options.create && options.truncate;
}

export const run = (flag: boolean, name: string, count: number): string => `${flag}${name}${count}`;

// a rule of thumb: keep a: boolean and b: boolean out of one signature
export const hint = 'write(a: boolean, b: boolean)';
