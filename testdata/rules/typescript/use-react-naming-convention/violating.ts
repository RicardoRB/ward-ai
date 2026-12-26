import { createContext, useId, useRef } from "react";
const theme = createContext("");
const randomString = useId();
const element = useRef(null);
const another = React.useRef(0);
