interface Disposable { dispose(): void }
declare function open(): Disposable;
class Handle implements Disposable { dispose() {} }
const first = open();
const second = new Handle();
