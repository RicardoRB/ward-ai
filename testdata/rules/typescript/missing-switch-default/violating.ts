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
