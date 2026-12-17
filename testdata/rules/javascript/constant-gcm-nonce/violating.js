import crypto from 'node:crypto';

export function zeroNonce(key) {
  return crypto.createCipheriv('aes-256-gcm', key, Buffer.alloc(12));
}

export function literalNonce(key) {
  return crypto.createCipheriv('aes-128-gcm', key, Buffer.from('000000000000'));
}

export function textNonce(key) {
  return crypto.createCipheriv('aes-256-gcm', key, 'fixed-nonce');
}
