export function token() {
  return Math.random().toString(36);
}

export function declared() {
  const sessionToken: string = Math.random().toString(36);
  return sessionToken;
}

export function assigned(user: any) {
  user.resetKey = String(Math.random());
}

export const options = { apiSecret: Math.random().toString(16) };

export class Issuer {
  private nonce = Math.random();

  sessionCookie() {
    return Math.floor(Math.random() * 1e9);
  }
}

export function nearVariants(request: any) {
  const csrfToken = Math.random().toString(36);
  request.sessionId = Math.random().toString(36);
  const passwordSalt = String(Math.random());
  const uuidSeed = Math.random();
  return [csrfToken, passwordSalt, uuidSeed];
}

export function qualifiedIds(request: any) {
  const csrfTokenId = Math.random().toString(36);
  request.authId = Math.random().toString(36);
  const resetId = String(Math.random());
  const otp_id = Math.random();
  return [csrfTokenId, resetId, otp_id];
}

export function createSessionToken() {
  const prefix = 'sess-';
  return prefix + Math.random();
}
