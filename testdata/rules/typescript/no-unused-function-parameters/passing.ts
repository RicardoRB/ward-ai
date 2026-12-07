function foo(myVar) {
  console.log(myVar);
}
function withObjectSpread({ a, ...rest }) {
  return rest;
}
function cancelAll(jobs: Array<{cancel?: (reason: Error) => void}>, reason: Error): void {
  for (const job of jobs) {
    job.cancel?.(reason);
  }
}
const listen = (onConnection?: (socket: object) => void) => (socket: object) => {
  onConnection?.(socket);
};
console.log(cancelAll, listen);

function parse(text: string): number;
function parse(text: string, radix: number): number;
function parse(text: string, radix?: number): number {
  return Number.parseInt(text, radix);
}

export const create = <T extends object>(Factory: new (options: object) => T): {value: T} => {
  const value: T = new Factory({});
  return {value};
};

export {parse};

declare function clear(timeout: number): void;
export const install = (target: {clearTimeout?: (timeout: number) => void}) => {
  target.clearTimeout = (timeout: number) => {
    if (timeout) {
      clear(timeout);
    }
  };
};

export class Props {
  constructor(
    private readonly app: object,
    public name: string,
    protected tag: string,
    readonly id: number,
    @Inject() private dep: object,
  ) {}
}

const ifRead = (flag: boolean) => {
  if (flag) {
    return 1;
  }
};
const nestedRead = (level: number) => {
  return () => level;
};
const defaultRead = (seed: number) => {
  const { value = seed } = {} as { value?: number };
  return value;
};
const whileRead = (count: number) => {
  while (count) {
    count -= 1;
  }
};
console.log(ifRead, nestedRead, defaultRead, whileRead);
const pairValue = (key, value) => value;
function lastOfThree(a, b, c) {
  return c;
}
const defaultsBeforeUsed = (a = 1, b = 2, c) => c;
const destructuredBeforeUsed = ({ a }, [b], c) => c;
const plainBeforeDestructured = (a, { b }) => b;
