
type Names = Record<string, number>;
interface Open {
  [key: string]: number;
}
type Mixed = { [key: string]: number; size: number };
type Plain = { size: number };
// type X = { [key: string]: number };
const text = 'type X = { [key: string]: number };';
type Tree = { [key: string]: Tree };
type Json = string | number | { [key: string]: Json } | Json[];
type Wrapper = Array<{ [key: string]: Wrapper }>;
