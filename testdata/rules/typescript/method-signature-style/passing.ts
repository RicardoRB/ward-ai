// load(id: string): void in a comment
const note = "load(id: string): void";
interface Api {
  load: (id: string) => void;
}
class C {
  static load(id: string): void {}
}
