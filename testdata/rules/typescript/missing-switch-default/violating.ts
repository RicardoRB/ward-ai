export function label(x: number): string {
  switch (x) {
    case 1:
      return 'one';
  }
  return 'other';
}

type Side = 'left' | 'right' | 'top';

export function offset(side: Side): number {
  switch (side) {
    case 'left':
      return -1;
    case 'right':
      return 1;
  }
  return 0;
}

export function toggle(open: boolean): string {
  switch (open) {
    case true:
      return 'open';
  }
  return 'closed';
}

enum Color {
  Red,
  Green,
  Blue,
}

export function paint(color: Color): string {
  switch (color) {
    case Color.Red:
      return 'red';
    case Color.Green:
      return 'green';
  }
  return 'blue';
}

export function describe(value: unknown): string {
  switch (typeof value) {
    case 'string':
      return 'text';
    case 'number':
      return 'count';
  }
  return 'other';
}

export function grade(score: number): string {
  switch (true) {
    case score > 90:
      return 'high';
    case score > 50:
      return 'middle';
  }
  return 'low';
}

export class Parser {
  private format: string = 'json';

  parse(text: string): unknown {
    switch (this.format) {
      case 'json':
        return JSON.parse(text);
    }
    return text;
  }
}
export function partly(key: `to-${'left' | 'right'}`) {
  switch (key) {
    case 'to-left': return 1;
  }
}

type Verb = 'add' | 'remove' | 'clear';
interface Action { type: Verb; id: number }

export const count = (state: number, action: Action): number => {
  switch (action.type) {
    case 'add': return state + 1;
    case 'remove': return state - 1;
  }
  return state;
};

export const last = (state: number, action: Action): number => {
  switch (action.type) {
    case 'add': return action.id;
  }
  return state;
};

export const first = (verb: Verb): number => {
  switch (verb) {
    case 'add': return 1;
  }
  return 0;
};

export const expressed = function (verb: Verb): number {
  switch (verb) {
    case 'add': return 1;
  }
  return 0;
};

export const reducers = {
  first(verb: Verb): number {
    switch (verb) {
      case 'add': return 1;
    }
    return 0;
  },
  second(verb: Verb): number {
    switch (verb) {
      case 'add': return 2;
    }
    return 0;
  },
  get third(): number {
    const verb: Verb = 'add';
    switch (verb) {
      case 'add': return 3;
    }
    return 0;
  },
};

export const destructured = ({ action }: { action: Action }): number => {
  switch (action.type) {
    case 'add': return 1;
  }
  return 0;
};

export const local = (load: () => Verb): number => {
  const verb: Verb = load();
  switch (verb) {
    case 'add': return 1;
  }
  return 0;
};

type Tone = 'info' | 'warning';

export function badge(tone: Tone) {
  function color() {
    switch (tone) {
      case 'info': return 'a';
    }
    return 'b';
  }
  function icon() {
    switch (tone) {
      case 'info': return 'a';
    }
    return 'b';
  }
  return [color(), icon()];
}

export class Badge {
  private tone: Tone = 'info';

  render() {
    const color = () => {
      switch (this.tone) {
        case 'info': return 'a';
      }
      return 'b';
    };
    const icon = () => {
      switch (this.tone) {
        case 'info': return 'a';
      }
      return 'b';
    };
    return [color(), icon()];
  }
}

const shown: Tone = 'info';

export const shade = () => {
  switch (shown) {
    case 'info': return 'a';
  }
  return 'b';
};

export const mark = () => {
  switch (shown) {
    case 'info': return 'a';
  }
  return 'b';
};

type Look = { mode: 'a' | 'b'; kind?: 'x' | 'y' };
interface Task { type: 'add' | 'remove' }

export const literalPattern = ({ mode }: { mode: 'a' | 'b' }) => {
  switch (mode) {
    case 'a': return 1;
  }
  return 0;
};

export const aliasPattern = ({ mode }: Look) => {
  switch (mode) {
    case 'a': return 1;
  }
  return 0;
};

export function renamedPattern({ type: wanted }: Task) {
  switch (wanted) {
    case 'add': return 1;
  }
  return 0;
}

export function defaultedPattern({ kind = 'x' }: Look) {
  switch (kind) {
    case 'x': return 1;
  }
  return 0;
}

export function optionalPattern({ kind }: Look) {
  switch (kind) {
    case 'x': return 1;
    case 'y': return 2;
  }
  return 0;
}

export function constPattern(action: Task) {
  const { type } = action;
  switch (type) {
    case 'add': return 1;
  }
  return 0;
}

export function loopMember(tasks: Task[]) {
  for (const task of tasks) {
    switch (task.type) {
      case 'add': return 1;
    }
  }
  return 0;
}

type Act = { type: 'add' | 'remove' };
declare function isAdd(act: Act): act is Act & { type: 'add' };
declare function log(value: unknown): void;

export function loggedObject(act: Act) {
  log(act);
  switch (act.type) {
    case 'add': return 1;
  }
  return 0;
}

export function loggedBesideACondition(act: Act, ready: boolean) {
  ready && log(act);
  if (ready) log(act);
  switch (act.type) {
    case 'add': return 1;
  }
  return 0;
}

export function guardedAfter(act: Act) {
  switch (act.type) {
    case 'add': return 1;
  }
  if (isAdd(act)) return 2;
  return 0;
}

export function guardedElsewhere(acts: Act[], act: Act) {
  const added = acts.filter((act) => (isAdd(act) ? 1 : 0));
  switch (act.type) {
    case 'add': return added;
  }
  return 0;
}

export function keptSource(act: Act) {
  const { type } = (act satisfies Act)!;
  switch (type) {
    case 'add': return 1;
  }
  return 0;
}

export function keptList(acts: Act[]) {
  for (const each of acts!) {
    switch (each.type) {
      case 'add': return 1;
    }
  }
  return 0;
}
