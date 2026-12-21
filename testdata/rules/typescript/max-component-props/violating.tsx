import React, { forwardRef, memo } from 'react';

export function Card({ a, b, c, d, e, f, g, h, i, j, k, l }: Props) {
  return <div>{a}</div>;
}

export const Arrow = ({ a, b, c, d, e, f, g, h, i, j, k }: Props) => <p>{a}</p>;

export const Wrapped = memo(function Inner({ a, b = 1, c, d, e, f, g, h, i, j, k }: Props) {
  return <p>{a}</p>;
});

export const Forwarded = React.forwardRef(({ a, b, c, d, e, f, g, h, i, j, k }: Props, ref) => (
  <p ref={ref}>{a}</p>
));

export function WithRest({ a, b, c, d, e, f, g, h, i, j, k, ...rest }: Props) {
  return <div {...rest}>{a}</div>;
}
