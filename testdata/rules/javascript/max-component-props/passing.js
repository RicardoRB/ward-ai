import { memo } from 'react';

export function Card({ a, b, c, d, e, f, g, h, i, j }) {
  return <div>{a}</div>;
}

export const Rest = ({ a, b, c, d, e, f, g, h, i, j, ...rest }) => <div {...rest}>{a}</div>;

export const Nested = memo(({ a: { x, y, z }, b, c, d, e, f, g, h, i, j }) => <p>{x}</p>);

export function Whole(props) {
  const { a, b, c, d, e, f, g, h, i, j, k, l } = props;
  return <div>{a}</div>;
}

function helper({ a, b, c, d, e, f, g, h, i, j, k, l }) {
  return a + b;
}

function Shape({ a, b, c, d, e, f, g, h, i, j, k, l }) {
  return a + b;
}

const options = ({ a, b, c, d, e, f, g, h, i, j, k, l }) => <div>{a}</div>;

export function Small({ a = { b: 1, c: 2, d: 3, e: 4, f: 5, g: 6, h: 7, i: 8, j: 9, k: 10, l: 11 } }) {
  return <div>{a}</div>;
}
