// @flow
function Item(
  ...props: ItemProps
) {}
function Many(
  first: string,
  ...rest: Array<number>
): void {}
const arrow = (
  ...args: Args
) => args;
