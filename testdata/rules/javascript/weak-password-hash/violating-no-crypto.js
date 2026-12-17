export function store(password) {
  return createHash('sha256').update(password).digest('hex');
}
