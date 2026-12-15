class Fine
{
    void Run(object sink, int x)
    {
        (string name, int age) kept = ("a", 1);
        sink.Equals(kept);

        (string name, int age) viaItem = ("a", 1);
        sink.Equals(viaItem.Item1 + viaItem.name);

        (string name, int age) partial = ("a", 1);
        sink.Equals(partial.name);
        partial = ("b", 2);

        (string, int) unnamed = ("a", 1);
        sink.Equals(unnamed.Item1);

        (int clash, int other) shadow = (1, 2);
        sink.Equals(shadow.clash + x);
        int clash = 3;

        (int left, int right) unused = (1, 2);

        var single = (only: 1, 2);
        sink.Equals(single.only);

        (int a, int b) text = (1, 2);
        sink.Equals(text.ToString());
    }
}
