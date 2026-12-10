import * as React from 'react';

function render(element: React.Element<any>, root: Root): void {
  root.render(element);
}

describe('flight', () => {
  let container: HTMLElement;
  const items: Array<{a: [number, string]}> = [];

  it('renders', async () => {
    const App = ({name}: {name: string}) => <div className="x">{name}</div>;
    const result = await readInto<string>(container, (x: Array<string>) => (
      <App name={x[0]} />
    ));
    render(<App name="y" />, createRoot(container));
    const list = useMemo<Array<number>>(() => [1, 2], []);
    expect(result).toBe(1 < 2 ? 'a' : 'b');
  });

  async function readInto<T>(el: HTMLElement, fn: (x: Array<T>) => React.Node): Promise<T> {
    return (fn([]): any);
  }
});
