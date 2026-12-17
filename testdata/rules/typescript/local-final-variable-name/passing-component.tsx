export function view(ref: unknown) {
  const Child = vi.fn(() => null);
  const App = forwardRef(() => null);
  return (
    <div>
      <Child />
      <App ref={ref} />
    </div>
  );
}
