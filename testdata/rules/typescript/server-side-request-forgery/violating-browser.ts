import express from 'express';

// A server file names a server framework, so a mention of document does not hide the finding.
export const isServer = typeof document === 'undefined';

export function handler(req: express.Request) {
  return fetch(req.query.url);
}
