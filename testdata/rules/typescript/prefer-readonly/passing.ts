export class Counter {
  private count = 0;
  private total = 0;
  private name = 'a';
  private readonly fixed = 1;
  private later: number;
  private queue: string[] = [];
  private unused: number;
  /** Whether it is open. */
  public open = true;
  #hidden = 1;
  @Inject() private service: object;

  constructor(id: number) {
    this.later = id;
    setTimeout(() => {
      this.later = 2;
    });
  }

  bump(): void {
    this.count++;
    this.total += 2;
    [this.name] = ['b'];
    this.#hidden = this.fixed;
    this.queue.push('x');
  }

  reset(other: Counter): void {
    other.queue = [];
  }
}

// private size = 10;
export const text = 'private size = 10;';
