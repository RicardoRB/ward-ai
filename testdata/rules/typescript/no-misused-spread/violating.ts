const list = [1, 2];
export const fromArray = { ...[1, 2] };
export const fromString = { ...'abc' };
export const fromFunction = { ...(() => 1) };
export const fromMap = { ...new Map() };
export const letters = [...'abc'];
export const fromClass = { ...class {} };
