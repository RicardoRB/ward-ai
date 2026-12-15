interface Router {
  match(path: string): string;
}
class RegExpRouter implements Router {
  match: (path: string) => string = (path) => path;
}
