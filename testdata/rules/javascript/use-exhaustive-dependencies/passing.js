import * as React from 'react';
import { useCallback, useEffect, useMemo, useReducer, useRef, useState, useTransition } from 'react';
import { useEffect as other } from './my-hooks';

const limit = 10;

export function Counter(props) {
  const [count, setCount] = useState(0);
  const ref = useRef(null);
  const ratio = 2;
  const label = props.id;

  useEffect(() => {
    document.title = label + count + limit + ratio;
    ref.current = count;
  }, [label, count]);

  const add = useCallback(() => setCount(count + 1), [count]);
  const view = useMemo(() => props.items.length, [props.items]);
  const covered = useMemo(() => props.id, [props]);
  useEffect(() => {
    run();
  });
  other(() => label, []);

  useEffect(() => {
    const local = label + 1;
    run(local);
  }, [label]);

  return [add, view, covered];
}

export function Stable({ cell, text }) {
  const box = useRef(null);
  const qualified = React.useRef(null);
  const [widths, setWidths] = useState([]);
  const [, setSkipped] = useState();
  const [mode, setMode] = React.useState('a');
  const [state, dispatch] = useReducer(reduce, initial);
  const [other, send] = useReducer(reduce, 1, init);
  const [pending, start] = useTransition();
  useEffect(() => {
    box.current?.focus();
    qualified.current = box.current;
    setWidths(measure());
    setSkipped('x');
    setMode('b');
    dispatch(next);
    send(next);
    start(() => run(text, cell));
  }, [cell, text]);
  return [widths, mode, state, other, pending];
}

export function CallbackInputs({ id }) {
  const box = useRef(null);
  const [rows, setRows] = useState([]);
  const clear = useCallback(() => setRows([]), []);
  const focus = useCallback(() => box.current?.focus(), []);
  const reset = useCallback(() => {
    clear();
    focus();
    setRows([]);
  }, []);
  const outer = React.useCallback(() => reset(), []);
  useEffect(() => {
    clear();
    focus();
    reset();
    outer();
    run(id);
  }, [id]);
  return rows;
}

export function MemoKey({ first, second }) {
  const key = useMemo(() => `${first}-${second}`, [first, second]);
  const joined = first + second;
  useEffect(() => {
    run(first, second);
  }, [key, first, second]);
  useEffect(() => {
    run(first, second);
  }, [joined, first, second]);
}

export function NestedCalls() {
  const [, setX] = useState();
  const [count, setCount] = useState(0);
  const quiet = useCallback(() => {
    setX('a');
    setCount([1].length);
  }, []);
  const live = useCallback(() => setCount(count + 1), [count]);
  useEffect(() => {
    quiet();
    live();
  }, [live]);
}

export function ListedCallback() {
  const add = useCallback(() => run('x'), []);
  useEffect(() => add('x'), [add]);
}
