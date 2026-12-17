// <Fragment></Fragment> in a comment
const note = "<Fragment></Fragment>";
const a = <><b /></>;
const b = <React.Fragment key="k"><b /></React.Fragment>;
const c = <Fragment key={k}><b /></Fragment>;
