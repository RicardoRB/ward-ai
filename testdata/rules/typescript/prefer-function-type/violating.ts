
interface Handler {
  (event: string): void;
}
interface Mapper<T> {
  (value: T): T;
}
namespace Local {
  interface Callback {
    (code: number): void;
  }
}
