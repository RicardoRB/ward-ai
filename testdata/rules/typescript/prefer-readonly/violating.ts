export class Cache {
  private size = 10;
  private label: string;
  #secret = 'k';

  constructor(label: string) {
    this.label = label;
  }

  describe(): string {
    return `${this.label}:${this.size}:${this.#secret}`;
  }
}
