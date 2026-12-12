
const year = /(?<year>\d{4})-(?<month>\d{2})/;
const plain = /(?:ab)+/;
const ahead = /a(?=b)(?!c)(?<=d)(?<!e)/;
const escaped = /\(a\)/;
const inClass = /[(]a/;
// const x = /(a)/;
const text = '/(a)/';
