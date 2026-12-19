function load(): Promise<number> {
  return fetchNumber();
}
const read = (): Promise<string> => fetchText();
const open = function (): Promise<void> {
  return fetchNothing();
};
class Client {
  send(): Promise<boolean> {
    return fetchFlag();
  }
}
declare function fetchNumber(): Promise<number>;
declare function fetchText(): Promise<string>;
declare function fetchNothing(): Promise<void>;
declare function fetchFlag(): Promise<boolean>;
