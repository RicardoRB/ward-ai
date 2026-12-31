declare const point: { x: number };
const text = `${point}`;
const label = String(point);
const same = point.toString();
const raw = String.raw`a ${point} b`;
