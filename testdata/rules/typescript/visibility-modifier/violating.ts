class Account {
  owner = "";
  public balance = 0;
  protected limit = 10;
  readonly id = 1;
  static total = 0;
  constructor(public name: string, protected note: string) {}
}
