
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
export function oneWay(flag: boolean): string {
  let maybe: string;
  if (flag) {
    maybe = 'a';
  }
  return maybe! ?? '';
}
export function noDefault(kind: number): string {
  let perhaps: string;
  switch (kind) {
    case 1:
      perhaps = 'a';
  }
  return perhaps! ?? '';
}
export function caught(load: () => string): string {
  let lost: string;
  try {
    lost = load();
  } catch {
    console.info('failed');
  }
  return lost! ?? '';
}
