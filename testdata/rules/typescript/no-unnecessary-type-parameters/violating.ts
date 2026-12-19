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
