export function sign(n: number): 0 | -1 | 1 {
  return n === 0 ? 0 : n < 0 ? -1 : 1;
}
type Offset = -0.5 | 0.5;
type Small = -1n | 0n | 1n;
type Pair = [-1, 1];
type Named = [low: -1, high: 1];
interface Axis {
  direction: -1 | 1;
  readonly step?: -2;
}
declare function turn(by: -90 | 90): -1n;
const half: -0.5 = -0.5;
let delta: Array<-1 | 1> = [];
