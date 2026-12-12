export class Builder {
  private parts: string[] = [];

  add(part: string): this {
    this.parts.push(part);
    return this;
  }

  copy(): Builder {
    const next = new Builder();
    next.parts = [...this.parts];
    return next;
  }

  maybe(flag: boolean): Builder {
    return flag ? this : new Builder();
  }

  lazy(): Builder {
    const make = (): Builder => new Builder();
    return make();
  }

  static create(): Builder {
    return new Builder();
  }

  infer() {
    return this;
  }
}

// add(part: string): Builder { return this; } in a comment
export const text = 'add(part: string): Builder { return this; }';
