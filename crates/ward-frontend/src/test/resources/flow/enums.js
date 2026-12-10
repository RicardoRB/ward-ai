// @flow
enum Status { Active, Off }
enum E of string { A = 'a', B = 'b' }
export enum Level {
  Low = 1,
  High = 2,
}
enum Flags of boolean { On = true, Off = false }
enum Open {
  A,
  B,
  ...
}
const s = Status.Active;
