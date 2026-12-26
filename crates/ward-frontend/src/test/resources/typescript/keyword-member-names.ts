export type Flags = { abstract: Set<string>; accessor?: boolean };

export interface Field {
  name: string
  in: string
  instanceof?: string
  /** asks the owner */ in<T>(value: T): T
}

export abstract class Shape {
  abstract area(): number;
  readonly abstract: boolean = false;
}
