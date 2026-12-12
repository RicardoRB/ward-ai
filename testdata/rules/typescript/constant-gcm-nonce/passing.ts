import crypto from 'node:crypto';

export function fresh(key: Buffer) {
  return crypto.createCipheriv('aes-256-gcm', key, crypto.randomBytes(12));
}

export function passed(key: Buffer, nonce: Buffer) {
  return crypto.createCipheriv('aes-256-gcm', key, nonce);
}

export function otherMode(key: Buffer) {
  return crypto.createCipheriv('aes-256-cbc', key, Buffer.alloc(16));
}
// return crypto.createCipheriv('aes-256-gcm', key, Buffer.alloc(12));
const quoted1032 = "return crypto.createCipheriv('aes-256-gcm', key, Buffer.alloc(12));";
const templated1032 = `return crypto.createCipheriv('aes-256-gcm', key, Buffer.alloc(12));`; // ward #1032
