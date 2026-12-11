/** Shapes. */
export class Shape {}

/** Computes the area. */
export function area(): number {
  return 1;
}

export type Callable = {
  /**
  Documents the call signature below.
  */
  <T>(schema?: undefined): Promise<T>;
};

/**
Documents the class below, past a line comment.
*/
// a line comment between the documentation and the declaration
export class Documented {}

export const handlers = {
  /**
  Documents the property below.
  */
  serial: () => 1,
};

export interface Box {
  /** The width. */
  readonly width: number;
  /** The height. */
  readonly height?: number | undefined;
}

/** Declares the module shape. */
declare module './shape' {
  interface Shape {
    extra: number;
  }
}

/** @ts-ignore cast variance */
export type Alias = number;

export namespace Forms {
  /** A method. */
  type Method = 'get' | 'post' | 'dialog'
  /** An encoding. */
  type Encoding =
    | 'application/one'
    | 'text/plain'
  export interface Props<Input = unknown> {
    /** The version. */
    readonly version: 1;
    /** Inferred types. */
    readonly types?: Kinds<Input> | undefined;
  }
}

export function connect(
  host: string,
  /**
   * @deprecated Pass the port inside the options object instead.
   */
  port: number = 80,
  /** Settings kept for the connection. */
  options?: { secure: boolean },
): string {
  return host + port + String(options);
}

const first = 1;
const second = 2;
export {
  /** @deprecated Use `second` instead. */
  first as legacy,
  /** The second value. */
  second,
};
