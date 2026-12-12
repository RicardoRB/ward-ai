const a = /abc/;
const b = new RegExp(pattern);
export function anchored(word) {
  return new RegExp('^' + word + '$', 'i');
}
