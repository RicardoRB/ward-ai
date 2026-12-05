/**
 * Copyright header
 *
 * @flow strict-local
 * @format
 */

'use strict';

import type {Node} from './node';
import * as React from 'react';

export const double = (x: number): number => x * 2;

export function useValue<T>(initial: T): [T, (T) => void] {
  const [state, setState] = React.useState<T>(initial);
  return [state, setState];
}

export default class Widget extends React.Component<Props, State> {
  state: State = {open: false};
  static defaultProps: $Shape<Props> = {};
  timer: ?TimeoutID = null;

  componentDidMount(): void {
    this.timer = setTimeout(() => this.setState({open: true}), 10);
  }

  render(): React.Node {
    const {items}: Props = this.props;
    return items.length > 0 ? <List items={items} /> : null;
  }
}

function pick<K: string, V>(map: {[K]: V}, key: K, fallback?: V = undefined): ?V {
  if (map[key] != null) {
    return map[key];
  }
  for (const [name, value]: [string, number] of entries(map)) {
    callback(name, value);
  }
  try {
    run();
  } catch (error) {
    report((error: any));
  }
  return fallback ?? null;
}

const handlers = {
  onOpen: (event: Event): void => {},
  async onClose(code: number): Promise<number> {
    return code > 0 ? code : await next(code);
  },
};

const mapped = items.map((item: Item, index: number): string => `${index}: ${item.name}`);
const sum = (a: number, b: number) => a + b;
const first = (list: Array<{|id: number|}>) => list[0];
const lessThan = a < b ? a : b;

module.exports = {double, pick, handlers, mapped, sum, first, lessThan};
