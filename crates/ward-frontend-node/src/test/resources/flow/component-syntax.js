// @flow
export component Card(title: string, count: number = 1, ...rest: Props) renders Button {
  return <Button title={title} />;
}
export default component Panel<T>(items: Array<T>, 'aria-label' as label: string) renders? Card {
  return null;
}
component Many(first?: string, ref: React.RefSetter<T>) renders* Card {
  return null;
}
component Bare() {
  return <div />;
}
