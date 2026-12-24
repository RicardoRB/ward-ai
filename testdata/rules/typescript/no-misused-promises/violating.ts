async function ok(): Promise<boolean> {
  return true;
}
if (ok()) {
}
declare const always: Promise<number>;
if (always) {
}
declare const both: Promise<number> | Promise<string>;
if (both) {
}
declare const loudest: Promise<() => void>;
if (loudest) {
}
declare const eitherway: Promise<() => void> | Promise<{ stop: () => void }>;
if (eitherway) {
}
