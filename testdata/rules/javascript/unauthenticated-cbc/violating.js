import crypto from 'crypto';

export function seal(key, iv) {
  return crypto.createCipheriv('aes-256-cbc', key, iv);
}

export function open(key, iv) {
  return crypto.createDecipheriv("aes-128-CBC", key, iv);
}
