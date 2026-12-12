import { forwardRef } from "react";
const A = React.forwardRef((props, ref) => null);
const B = forwardRef(function (props, ref) {
  return null;
});
