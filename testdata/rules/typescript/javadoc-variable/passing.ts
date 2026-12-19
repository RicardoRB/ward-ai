export class Settings {
  /** How often to retry. */
  retries = 3;
  /** The timeout in seconds. */
  timeout = 10;
  private readonly secret = 'x';
  protected readonly seed = 1;
  readonly #hidden = 2;
  run = (): void => {};
  handler: () => void = () => {};
}

class Local {
  count = 0;
}

export interface Named {
  /** The label. */
  label: string;
  describe(): string;
}

// export class Skipped { value = 1; }
export const text = 'export class Skipped { value = 1; }';
