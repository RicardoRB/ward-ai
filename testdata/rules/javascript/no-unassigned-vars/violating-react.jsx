import { useEffect } from "react";
let input;
useEffect(() => input?.focus());
export const view = () => <input ref={input} />;
