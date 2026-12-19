function MyComponent(props) {
  return <div>{props.name}</div>;
}
const helper = () => 1;
const lower = () => <div />;
const Value = 5;
const Wrapped = memo(() => <div />);
const Plain = () => 1;
