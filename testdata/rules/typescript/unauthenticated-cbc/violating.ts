import crypto from 'crypto';

export function seal(key: any, iv: any) {
  return crypto.createCipheriv('aes-256-cbc', key, iv);
}

export function open(key: any, iv: any) {
  return crypto.createDecipheriv("aes-128-CBC", key, iv);
}
