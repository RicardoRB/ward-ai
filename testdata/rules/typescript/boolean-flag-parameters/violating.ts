export function open(path: string, create: boolean, truncate: boolean): string {
  return `${path}${create}${truncate}`;
}

export const run = (fast: boolean, loud?: boolean): boolean => fast && Boolean(loud);

export class Writer {
  public write(data: string, flush: boolean, sync: boolean): string {
    return `${data}${flush}${sync}`;
  }
}
