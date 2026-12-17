class Account {
  private owner = "";
  #secret = 1;
  private readonly id = 1;
  static readonly LIMIT = 10;
  readonly static OTHER = 11;
  @Input() title = "";
  protected readonly view = 1;
  private text = "public balance = 0";
  // balance = 0;
  constructor(private name: string, readonly raw: string, plain: number) {}
  total(): number {
    return 1;
  }
  get size(): number {
    return 2;
  }
}
