async function load(): Promise<number> {
  return fetchNumber();
}
const read = async (): Promise<string> => fetchText();
function maybe(): Promise<number> | undefined {
  return undefined;
}
function plain(): number {
  return 1;
}
declare function overload(): Promise<number>;
abstract class Base {
  abstract run(): Promise<void>;
}
declare function fetchNumber(): Promise<number>;
declare function fetchText(): Promise<string>;
