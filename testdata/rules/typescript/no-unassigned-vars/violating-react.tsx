import { useEffect } from "react";
let input: HTMLInputElement | undefined;
useEffect(() => input?.focus());
export const view = () => <input ref={input} />;
