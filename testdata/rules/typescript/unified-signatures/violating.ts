export function format(value: string): string;
export function format(value: number): string;
export function format(value: string | number): string {
  return String(value);
}

export class Reader {
  read(path: string): string;
  read(path: string, encoding: string): string;
  read(path: string, encoding?: string): string {
    return path + (encoding ?? '');
  }
}
