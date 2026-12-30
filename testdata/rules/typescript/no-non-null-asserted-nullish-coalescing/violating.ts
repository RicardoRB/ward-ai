
value! ?? fallback;
const x = object.name! ?? 'none';
let assigned: string;
assigned = read();
assigned! ?? '';
let valued: string = read();
valued! ?? '';
let definite!: string;
definite! ?? '';
let optional: string | undefined;
optional! ?? '';
let late: string;
const readLate = () => late! ?? '';
late = read();
