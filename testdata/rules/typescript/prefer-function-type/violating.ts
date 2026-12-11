
interface Handler {
  (event: string): void;
}
interface Mapper<T> {
  (value: T): T;
}
