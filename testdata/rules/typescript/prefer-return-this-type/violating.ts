export class Builder {
  private parts: string[] = [];

  add(part: string): Builder {
    this.parts.push(part);
    return this;
  }

  clear(): Builder {
    if (this.parts.length === 0) {
      return this;
    }
    this.parts = [];
    return this;
  }
}
