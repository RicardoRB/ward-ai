import crypto from 'crypto';

export function token() {
  return crypto.randomUUID();
}

// A random value that holds no secret is fine: UI choices, test data and operands.
export function pick(items: string[]) {
  const choice = items[Math.floor(Math.random() * items.length)];
  return choice;
}

export function captcha() {
  const left = Math.floor(Math.random() * 10);
  const right = Math.floor(Math.random() * 10);
  return { left, right };
}

export function jitter() {
  const delay = 100 + Math.random() * 50;
  return delay;
}

export function identity() {
  const identity = Math.random() > 0.5;
  return identity;
}

// An identifier that only keys a list entry or a DOM element need not be unpredictable.
export const genId = () => `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;

export function entries(items: any[]) {
  const itemId = Math.random().toString(36);
  const nextId = Math.floor(Math.random() * 1e6);
  return items.concat([{ itemId, nextId }]);
}

export function plainIds() {
  const elementId = Math.random().toString(36);
  const requestId = Math.random().toString(36);
  const rowId = Math.floor(Math.random() * 1e6);
  const authorId = Math.random();
  return [elementId, requestId, rowId, authorId];
}
// export function token() {
const quoted1032 = "export function token() {";
const templated1032 = `export function token() {`; // ward #1032

// A value that only labels or tells apart is not a secret, whatever it is called.
export function correlation() {
  const correlationId = Math.random().toString(36);
  const requestLabel = Math.floor(Math.random() * 1000);
  return [correlationId, requestLabel];
}
