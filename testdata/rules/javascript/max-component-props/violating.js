import React, { forwardRef, memo } from 'react';

export function Card({ a, b, c, d, e, f, g, h, i, j, k, l }) {
  return <div>{a}</div>;
}

export const Arrow = ({ a, b, c, d, e, f, g, h, i, j, k }) => <p>{a}</p>;

export const Wrapped = memo(function Inner({ a, b = 1, c, d, e, f, g, h, i, j, k }) {
  return <p>{a}</p>;
});

export const Forwarded = React.forwardRef(({ a, b, c, d, e, f, g, h, i, j, k }, ref) => (
  <p ref={ref}>{a}</p>
));

export function WithRest({ a, b, c, d, e, f, g, h, i, j, k, ...rest }) {
  return <div {...rest}>{a}</div>;
}
