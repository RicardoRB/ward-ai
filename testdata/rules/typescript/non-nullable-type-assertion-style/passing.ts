



declare const label: string | null;
declare const mixed: string | number | null;
declare const text: string;
const a = label!;
const b = label as string | null;
const c = mixed as string;
const d = text as string;
