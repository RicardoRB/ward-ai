export const f = (e: MouseEvent, c: CanvasRenderingContext2D, i: HTMLInputElement | null) => [e, c, i];
export const g = (p: PointerEvent, k: KeyboardEvent, r: Record<string, PromiseLike<number>>) => [p, k, r];
export type Handler = (event: WheelEvent, target: HTMLCanvasElement | SVGElement) => Partial<DOMRect>;
export type Opts = { signal?: AbortSignal; init?: RequestInit; mode: ScrollBehavior; rows: NodeListOf<Element> };
export type Fmt = Intl.NumberFormatOptions | PromiseConstructor | PropertyDescriptor | RegExpMatchArray;
