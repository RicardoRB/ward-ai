import { event } from "./bus";

declare const fetch: (url: string) => Promise<string>;

export function parameter(event: string) {
  return event;
}

export function local() {
  const fetch = (url: string) => url;
  return fetch("a");
}

export class Client {
  fetch(url: string) {
    return url;
  }
}

export const viaProperty = (client: Client, window: { fetch: string }) => client.fetch(window.fetch);
export const key = { fetch: 1, event: 2 };
export function typed(value: typeof globalThis) {
  return value;
}
export type Wrapper = { value: fetch; other: event };
export interface Holder {
  fetch: typeof fetch;
}
