export function load() {
  return fetch('http://api.example.com/v1/items');
}

export function socket() {
  return new WebSocket('ws://feed.example.com/live');
}

export function built(host) {
  return fetch(`http://${host}/x`);
}

const remoteHost = process.env.REMOTE_HOST;

export function viaRemoteVariable() {
  return fetch(`http://${remoteHost}:3000/health`);
}
