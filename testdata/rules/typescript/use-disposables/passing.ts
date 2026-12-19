




interface Disposable { dispose(): void }
declare function open(): Disposable;
declare function size(): number;
const count = size();
declare const known: Disposable;
const same = known;
