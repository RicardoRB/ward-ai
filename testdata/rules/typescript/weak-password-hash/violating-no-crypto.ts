export function store(password: string) {
  return createHash('sha256').update(password).digest('hex');
}
