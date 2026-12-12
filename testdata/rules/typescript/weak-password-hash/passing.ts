import crypto from 'crypto';

export function store(password: string, salt: string, payload: string) {
  const digest = crypto.createHash('sha256').update(payload).digest('hex');
  const stretched = crypto.pbkdf2Sync(password, salt, 600000, 32, 'sha256');
  return [digest, stretched];
}

// const plain = crypto.createHash('sha256').update(password).digest('hex');
const quoted1032 = "const plain = crypto.createHash('sha256').update(password).digest('hex');";
const templated1032 = `const plain = crypto.createHash('sha256').update(password).digest('hex');`; // ward #1032
