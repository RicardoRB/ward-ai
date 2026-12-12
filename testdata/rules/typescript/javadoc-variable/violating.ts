export class Settings {
  retries = 3;
  /** The timeout in seconds. */
  timeout = 10;
}

export interface Named {
  label: string;
}
