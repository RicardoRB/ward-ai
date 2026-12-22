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

export function Generic() {
  const [open, setOpen] = useState<boolean | null>(null);
  const [rows, setRows] = useState<string[]>([]);
  useEffect(() => {
    setOpen(true);
    setRows([]);
  }, []);
  return [open, rows];
}

export function Stable({ cell, text }: { cell: number; text: string }) {
  const box = useRef<HTMLDivElement>(null);
  const plain = useRef(null);
  const nested = useRef<Array<HTMLDivElement | null>>([]);
  const cast = useRef(null) as React.MutableRefObject<HTMLDivElement | null>;
  const qualified = React.useRef<HTMLDivElement>(null);
  const [widths, setWidths] = useState<number[]>([]);
  const [, setSkipped] = useState<string>();
  const [mode, setMode] = React.useState<'a' | 'b'>('a');
  const [state, dispatch] = useReducer<Reducer<State, Action>>(reduce, initial);
  const [other, send] = useReducer<Reducer<State, Action>, number>(reduce, 1, init);
  const [pending, start] = useTransition();
  useEffect(() => {
    box.current?.focus();
    plain.current = nested.current;
    cast.current = qualified.current;
    setWidths(measure());
    setSkipped('x');
    setMode('b');
    dispatch(next);
    send(next);
    start(() => run(text, cell));
  }, [cell, text]);
  return [widths, mode, state, other, pending];
}

export function CallbackInputs({ id }: { id: string }) {
  const box = useRef<HTMLDivElement>(null);
  const [rows, setRows] = useState<string[]>([]);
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

export function MemoKey({ first, second }: { first: string; second: string }) {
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
  const [, setX] = useState<string>();
  const [count, setCount] = useState<number>(0);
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

export function ListedCallback({ id }: { id: string }) {
  const [, setRows] = useState<string[]>([]);
  const clear = useCallback(() => setRows([]), []);
  const reset = useCallback(() => clear(), [clear]);
  useEffect(() => {
    clear();
    reset();
    run(id);
  }, [clear, reset, id]);
}
