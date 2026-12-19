







declare function log(message: string): void;
declare function compute(): number;
log("a");
void log("b");
const block = () => { log("c"); };
const value = compute();
const arrow = () => compute();
