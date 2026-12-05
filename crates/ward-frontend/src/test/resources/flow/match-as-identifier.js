// @flow
const match = 1;
const found = match(input);
const text = 'abc'.match(/b/);
text.match(input);
function useIt(match: string): string {
  return match;
}
const obj = {match(x: number) { return x; }, other: match};
class Matcher {
  match(x: number): number {
    return x;
  }
}
