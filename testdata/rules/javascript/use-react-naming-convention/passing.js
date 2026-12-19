import { createContext, useId, useRef } from "react";
const ThemeContext = createContext("");
const id = useId();
const myId = useId();
const ref = useRef(null);
const inputRef = useRef(null);
const value = compute();
