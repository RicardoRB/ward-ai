class Tuples
{
    (string, int) Make() => ("a", 1);

    void Run()
    {
        (string name, int age) customer = ("a", 1);
        var first = customer.Item1;
        var second = customer.Item2;

        var point = (x: 1, y: 2);
        var sum = point.Item1 + point.Item2;

        var mixed = (1, label: "z");
        var label = mixed.Item2;
    }
}
