interface Api {
  load(id: string): void;
  save?(value: number): Promise<void>;
}
type Shape = { area(): number };
