// @flow
type Maybe = ?string;
type Exact = {| id: number, name: string |};
type EmptyExact = {||};
type Spread = { ...Point, extra: boolean };
type Indexer = { [key: string]: number };
type Methods = { run(): void, +readOnly: string, -writeOnly: number, optional?: number };
type Fn = (string, number) => boolean;
type FnNamed = (name: string, ...rest: Array<number>) => void;
type Single = string => void;
type Union = 'a' | 'b' | 1 | true | null | void;
type Leading =
  | { kind: 'one' }
  | { kind: 'two', value: number };
type Inter = A & B & { extra: number };
type Arr = Array<?{| a: number |}>;
type Short = number[];
type Nested = Array<Array<string>>;
type Typeof = typeof value;
type Tuple = [number, ?string, Array<boolean>];
type Generic = <T>(x: T) => T;
type Any = *;
type Utility = $ReadOnly<{| id: $Keys<Obj> |}>;
type Callback = (?Error, ?string) => void;
type Indexed = Obj['key'];
type Opt = ?() => void;
function typed(x: ?(string | number), y: {| a: 1 |}, z: string => void): void {}
