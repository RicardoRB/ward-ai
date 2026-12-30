function count<T>(items: T[]): number {
  return items.length;
}
function make<T>(): T {
  return undefined as T;
}
class Store {
  read<R>(): R {
    return undefined as R;
  }
}
function size<T>(items: Array<T>): number {
  return items.length;
}
function fetched<T>(path: string): Promise<T> {
  return load(path);
}
