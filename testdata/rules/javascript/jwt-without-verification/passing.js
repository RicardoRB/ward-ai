import jwt from 'jsonwebtoken';

export function verify(token, key) {
  return jwt.verify(token, key, {
    algorithms: ['RS256'],
  });
}
// algorithms: ['none'],
const quoted1032 = "algorithms: ['none'],";
const templated1032 = `algorithms: ['none'],`; // ward #1032
