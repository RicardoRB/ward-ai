// eslint-disable-next-line no-console
console.log('first');

/* eslint-disable no-alert */
alert('second');

// biome-ignore lint/suspicious/noExplicitAny: kept for now
export const third: any = 1;

/** custom-lint-disable-line */
export const fourth = 4;
