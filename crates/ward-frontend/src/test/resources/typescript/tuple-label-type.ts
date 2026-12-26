const emit = define<{ copied: [type: string] }>();
const send = define<{ sent: [type?: string]; kept: [...type: string[]]; moved: [from: number, type: "a"] }>();
