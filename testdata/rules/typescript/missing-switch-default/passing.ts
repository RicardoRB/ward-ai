export function label(x: number): string {
  switch (x) {
    case 1:
      return 'one';
    default:
      return 'other';
  }
}

export function port(protocol: 'ws' | 'http'): number {
  switch (protocol) {
    case 'ws':
      return 81;
    case 'http':
      return 80;
  }
}

type Answer = "yes" | "no" | null | undefined;

export function reply(answer: Answer): number {
  switch (answer) {
    case 'yes':
      return 1;
    case 'no':
    case null:
    case undefined:
      return 0;
  }
}

export function flag(open: boolean): string {
  switch (open) {
    case true:
      return 'open';
    case false:
      return 'closed';
  }
}

enum Color {
  Red = 'r',
  Green = 'g',
}

export function paint(color: Color): string {
  switch (color) {
    case Color.Red:
      return 'red';
    case Color.Green:
      return 'green';
  }
}

export function single(mode: 'only'): number {
  switch (mode) {
    case 'only':
      return 1;
  }
}

export function weekend(day: 6 | 7): string {
  switch (day) {
    case 6:
      return 'saturday';
    case 7:
      return 'sunday';
  }
}

export function measure(value: unknown): number {
  switch (typeof value) {
    case 'string':
    case 'number':
    case 'bigint':
    case 'boolean':
      return 1;
    case 'symbol':
    case 'undefined':
      return 0;
    case 'object':
    case 'function':
      return 2;
  }
}

export function length(value: string | number): number {
  switch (typeof value) {
    case 'string':
      return value.length;
    case 'number':
      return value;
  }
}

export function sign(amount: number): string {
  const kind = amount > 0 ? 'gain' : 'loss';
  switch (kind) {
    case 'gain':
      return '+';
    case 'loss':
      return '-';
  }
}

export class Valve {
  private state: 'on' | 'off' = 'off';

  read(): number {
    switch (this.state) {
      case 'on':
        return 1;
      case 'off':
        return 0;
    }
  }

  warm(): number {
    if (this.state === 'off') {
      return 0;
    }
    switch (this.state) {
      case 'on':
        return 1;
    }
    return 2;
  }
}

export function narrowed(side: 'left' | 'right' | 'top'): number {
  if (side === 'top') {
    return 0;
  }
  switch (side) {
    case 'left':
      return -1;
    case 'right':
      return 1;
  }
}

declare const LEFT: 'left';

export function constants(side: 'left' | 'right'): number {
  switch (side) {
    case LEFT:
      return -1;
    case 'right':
      return 1;
  }
}

interface Targets {
  json: unknown;
  form: unknown;
}

export function target(name: keyof Targets): number {
  switch (name) {
    case 'json':
      return 1;
    case 'form':
      return 2;
  }
}
type Side = 'left' | 'right';
export function templated(key: `to-${Side}`) {
  switch (key) {
    case 'to-left': return 1;
    case 'to-right': return 2;
  }
}

type Mode = 'on' | 'off' | 'idle';

export const narrowedOutside = (mode: Mode, items: number[]) => {
  if (mode === 'idle') return [];
  return items.map(() => {
    switch (mode) {
      case 'on': return 1;
      case 'off': return 0;
    }
  });
};

export const narrowedInArrow = (mode: Mode) => {
  if (mode === 'idle') return 2;
  switch (mode) {
    case 'on': return 1;
    case 'off': return 0;
  }
};

export const steps = {
  go(mode: Mode) {
    if (mode === 'idle') return 2;
    const run = function () {
      switch (mode) {
        case 'on': return 1;
        case 'off': return 0;
      }
    };
    return run();
  },
};

export class Machine {
  private state: Mode = 'on';

  run(): number {
    if (this.state === 'idle') return 2;
    const next = () => {
      switch (this.state) {
        case 'on': return 1;
        case 'off': return 0;
      }
    };
    return next() ?? 0;
  }
}

export function narrowedByDeclaration(mode: Mode) {
  if (mode === 'idle') return 2;
  function run() {
    switch (mode) {
      case 'on': return 1;
      case 'off': return 0;
    }
  }
  return run();
}

export class Lamp {
  private state: Mode = 'on';

  run(items: number[]) {
    if (this.state === 'idle') return [];
    return items.map(() => {
      switch (this.state) {
        case 'on': return 1;
        case 'off': return 0;
      }
    });
  }
}

type Look = { mode: 'on' | 'off'; kind?: 'x' | 'y'; inner: { mode: 'on' | 'off' } };
type Either = { mode: 'on' } | { mode: 'off' };
interface Box<T> { mode: T }

export function everyCase({ mode }: Look) {
  switch (mode) {
    case 'on': return 1;
    case 'off': return 0;
  }
}

export function defaultRulesOutUndefined({ kind = 'x' }: Look) {
  switch (kind) {
    case 'x': return 1;
    case 'y': return 2;
  }
}

export function unreadPatterns({ inner: { mode } }: Look, [first]: Look[], { ...others }: Look) {
  switch (mode) {
    case 'on': return 1;
  }
  switch (first) {
    case 'on': return 1;
  }
  switch (others) {
    case 'on': return 1;
  }
  return 0;
}

export function unreadTypes({ mode: either }: Either, { mode: held }: Box<'on' | 'off'>) {
  switch (either) {
    case 'on': return 1;
  }
  switch (held) {
    case 'on': return 1;
  }
  return 0;
}

export function narrowedBeforeTaken(look: Look) {
  if (look.mode === 'off') return 0;
  const { mode } = look;
  switch (mode) {
    case 'on': return 1;
  }
}

export function namedInTheLoop(looks: Look[]) {
  for (const look of looks) {
    const own: string = look.inner.mode;
    switch (own.length) {
      case 1: return own;
      default: return '';
    }
  }
  return '';
}

type Act = { type: 'add' | 'remove' };
type Wide = { type: 'add' | 'remove' | 'clear' };
declare function isAdd(act: Act): act is Act & { type: 'add' };

export function castSource(a: unknown) {
  const { type } = a as { type: 'add' };
  switch (type) {
    case 'add': return 1;
  }
}

export function castTwice(wide: Wide) {
  const { type } = (wide as unknown as Act)!;
  switch (type) {
    case 'add': return 1;
    case 'remove': return 0;
  }
}

export function angleSource(wide: Wide) {
  const { type } = <{ type: 'add' }>wide;
  switch (type) {
    case 'add': return 1;
  }
}

export function castList(wides: Wide[]) {
  for (const each of wides as { type: 'add' }[]) {
    switch (each.type) {
      case 'add': return 1;
    }
  }
}

export function guardedLoop(acts: Act[]) {
  for (const each of acts) {
    if (!isAdd(each)) continue;
    switch (each.type) {
      case 'add': return 1;
    }
  }
}

export function guardedBlock(act: Act) {
  if (isAdd(act)) {
    switch (act.type) {
      case 'add': return 1;
    }
  }
}

export function guardedAnd(act: Act, run: (f: () => unknown) => unknown) {
  return isAdd(act) && run(() => {
    switch (act.type) {
      case 'add': return 1;
    }
  });
}

export function guardedTernary(holder: { act: Act }) {
  return isAdd(holder.act!) ? pick(() => {
    switch (holder.act.type) {
      case 'add': return 1;
    }
  }) : 0;
}

export function guardedWhile(act: Act) {
  while (isAdd(act)) {
    switch (act.type) {
      case 'add': return 1;
    }
  }
}

export function guardedFor(act: Act) {
  for (let i = 0; i < 1 && isAdd(act); i++) {
    switch (act.type) {
      case 'add': return 1;
    }
  }
}
