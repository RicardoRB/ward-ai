import jwt from 'jsonwebtoken';

export function verify(token: any, key: any) {
  return jwt.verify(token, key, {
    algorithms: ['RS256'],
  });
}
// algorithms: ['none'],
const quoted1032 = "algorithms: ['none'],";
const templated1032 = `algorithms: ['none'],`; // ward #1032
