export class Settings {
  /** How often to retry. */
  retries = 3;
  #hidden = 2;
  run = () => {};
}

class Local {
  count = 0;
}

// export class Skipped { value = 1; }
export const text = 'export class Skipped { value = 1; }';
