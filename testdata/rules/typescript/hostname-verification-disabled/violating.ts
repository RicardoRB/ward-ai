import tls from 'node:tls';

export const arrowUndefined = { checkServerIdentity: () => undefined };

export const emptyArrow = { checkServerIdentity: () => {} };

export const emptyFunction = { checkServerIdentity: function () {} };

export const returnsNothing = tls.connect({ checkServerIdentity: function () { return undefined; } });
