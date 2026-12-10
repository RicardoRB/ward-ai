export const Choice = () => <Picker<"left" | "right"> value="left" />;
export const Named = () => <Picker<string> value="name" />;
export const Nested = () => (
  <Table<Map<string, Array<number>>> rows={[]}>
    <Cell<{ id: number }> id={1} />
  </Table>
);
export const Member = () => <ui.List<Item, (a: Item) => void> items={items} />;
