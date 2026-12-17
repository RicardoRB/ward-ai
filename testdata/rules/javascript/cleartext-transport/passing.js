export function load() {
  return fetch('https://api.example.com/v1/items');
}

export function local() {
  return fetch('http://localhost:3000/health');
}

export function socket() {
  return new WebSocket('wss://feed.example.com/live');
}

const loopback = '127.0.0.1';

export function viaVariable() {
  return fetch(`http://${loopback}:3000/health`);
}

let loopbackHost;

export async function viaLoopbackHelper(helper) {
  [loopbackHost] = await helper.getLoopbackHost();
  return fetch(`http://${loopbackHost}:3000/health`);
}
