type Rows = (import("./store").Row)[];
type Hosts = (import("./store").Row & { hosts: string[] })[];
type Maybe = (import("./store").Row | null)[];
type Modules = (typeof import("./store"))[];
type Pages = (import("./store").Page<string>)[];
type Deep = ((import("./store").Row)[] | (import("./store").Page<number>)[])[];
type One = (import("./store").Row);
const cache = new Map<string, (import("./store").Row)[]>();
const lazy = (import("./store"));
async function first() {
  return (await import("./store")).rows;
}
