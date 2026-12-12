import crypto from 'crypto';

export function store(password: string, salt: string, request: any) {
  const plain = crypto.createHash('sha256').update(password).digest('hex');
  const weak = crypto.createHash('md5').update(request.body.password).digest('hex');
  const stretched = crypto.pbkdf2Sync(password, salt, 1000, 32, 'sha256');
  return [plain, weak, stretched];
}
