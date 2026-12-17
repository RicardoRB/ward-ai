export function total(values: number[]): number {
  const count = values.length;
  return count;
}

export async function load() {
  let Constructor;
  try {
    Constructor = (await import('./cache.js')).default;
  } catch {
    return undefined;
  }

  return new Constructor();
}

export const failure = (code: string) => {
  const error = new Error('failed');
  (error as Error & {code: string}).code = code;
  return error;
};

export async function spreadModule(g: () => Promise<object>) {
  const module: any = await g();
  return { ...module };
}

export function probe() {
  const first = makeSchema();
  type first = Parsed<typeof first>;
  const check: first = makeValue();
  return check;
}
export function describeShape() {
  const plain = makeSchema();
  type PlainBody = Parsed<ReturnType<typeof wrap<typeof plain>>>;
  const body: PlainBody = makeValue();
  return body;
}
