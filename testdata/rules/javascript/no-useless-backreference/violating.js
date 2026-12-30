const a = /\1(a)/;
const b = /(a\1)/;
const c = /(a)|\1/;
export const later = /(?<=\1)(a)/;
export const ahead = /(?=\1(a))b/;
