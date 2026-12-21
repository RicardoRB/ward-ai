// ; in a comment
const note = ";";
const a = 1;
for (;;) {
  break;
}

const queue: number[] = []
;[1, 2].forEach((n) => queue.push(n))
;(queue as number[]).push(3)
;`tag`.length
function guarded(): void {
  ;(queue as number[]).pop()
}

declare module 'a/*';
declare module 'shorthand'
declare module "quoted" ;
class Pointer {
  mouse = { click: () => {} };
  x = 1;
  static y = () => {};
  m(): void {}
}
