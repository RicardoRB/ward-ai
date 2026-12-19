




declare const raw: unknown;
declare const either: string | number;
declare const text: string;
declare const anything: any;
const a = text as string;
const b = either as string | number;
const c = raw as unknown;
const d = anything as string;
const e = raw as const;
const f = (raw as unknown) as string;
