'use strict';

let React;
let ReactDOMClient;
// $FlowFixMe[cannot-resolve-module]
const util = require('util');

function Component({children}: {children: React.Node}) {
  return <div>{children}</div>;
}

const identity = <T>(x: T): T => x;
const asyncGeneric = async <T>(x: T): Promise<T> => x;
const generic = function <T>(x: T): T { return x; };

describe('ReactFlightDOM', () => {
  beforeEach(() => {
    jest.resetModules();
    React = require('react');
  });

  async function act(callback: () => mixed): Promise<void> {
    await callback();
  }

  it('can render', async () => {
    const {Suspense} = React;
    function Text({children}: {children: string}): string { return children; }
    const stream = await serverAct(() =>
      ReactServerDOMServer.renderToReadableStream(<Suspense fallback={<p>loading</p>}><Text>hi</Text></Suspense>, webpackMap),
    );
    const [first, setFirst] = React.useState<?{a: number}>(null);
    const cb = React.useCallback((e: SyntheticEvent<HTMLInputElement>): void => {}, []);
    if (a < b && c > d) {
      const f = (a < b) > c;
    }
    const m = new Map<string, Array<{a: [number, string]}>>();
    const x = (y: any).z;
    const re = /ab+c/g;
    const t = `${a < 1 ? <b /> : null}`;
    expect(await act(async () => {
      root.render(<Component>{(v: number) => v}</Component>);
    })).toBe(undefined);
  });

  it('x', () => {
    const lazy: LazyComponent<{a: number}, Payload<{a: number}>> = {$$typeof: 1};
    const fn = (cb: (err: ?Error, res?: string) => void): void => {};
    type Local = {a: [number, string]};
    for (const [k, v]: [string, number] of entries) {}
    label: for (;;) { break label; }
  });
});
