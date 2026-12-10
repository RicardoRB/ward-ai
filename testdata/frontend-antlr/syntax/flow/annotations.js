// @flow
function add(a: number, b?: number, ...rest: Array<number>): number {
  return a + (b || 0) + rest.length;
}

const label: string = 'x', count: ?number = null;
let flag: boolean;
var pair: [number, string] = [1, 'a'];

const { first, second }: { first: string, second: number } = source();
const [head, tail]: Array<string> = list();

const arrow = (value: string, size: number = 3): string => value.repeat(size);
const single = async (item: Item): Promise<void> => {
  await save(item);
};

function withDefault({ id, name }: { id: number, name: string }, options: Options = {}) {
  return [id, name, options];
}

const obj = {
  method(x: number): number {
    return x;
  },
  key: 1,
  nested: { deep: 2 },
};
