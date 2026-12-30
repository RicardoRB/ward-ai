const a = /(a)\1/;
const b = /(?:a|(b))\1/;
const c = /(a)(b)\2/;
export const behind = /(?<=\1(a))b/;
export const notBehind = /(?<!\1(a))b/;
