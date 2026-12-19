import { event } from "./bus.js";

export function parameter(event) {
  return event;
}

export function local() {
  const fetch = (url) => url;
  return fetch("a");
}

export class Client {
  fetch(url) {
    return url;
  }
}

export const viaProperty = (client, window) => client.fetch(window.fetch);
export const key = { fetch: 1, event: 2 };
