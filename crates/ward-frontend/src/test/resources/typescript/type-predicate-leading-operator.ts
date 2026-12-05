export const isField = (target: Element | null): target is
  | HTMLInputElement
  | HTMLTextAreaElement => target !== null;
export function isBoth(value: unknown): value is
  & Named
  & Aged {
  return value !== null;
}
export function assertField(value: unknown): asserts value is
  | HTMLInputElement
  | HTMLSelectElement {
  if (value === null) {
    throw new Error('missing');
  }
}
