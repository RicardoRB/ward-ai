
value ?? fallback;
value! + 1;
(value!) ?? fallback;
// value! ?? fallback;
const text = 'value! ?? fallback';
let pending: string;
pending! ?? '';
function later() {
  let chosen: number;
  const value = chosen! ?? 0;
  chosen = 1;
  return value;
}
let kept: string;
kept! ?? '';
function inside() {
  let own: number | null;
  return own! ?? 0;
}
type Name = string;
let named: Name;
named! ?? "";
let later: string;
[1].forEach(() => {
  later = "a";
});
later! ?? "";
let half: string;
if (ready) half = "a";
half! ?? "";
