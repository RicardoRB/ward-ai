class Fine
{
    (string name, int age) Make() => ("a", 1);

    void Run()
    {
        (string name, int age) customer = ("a", 1);
        var first = customer.name;
        System.Console.WriteLine(customer);
        (string, int) plain = ("a", 1);
        var plainFirst = plain.Item1;
        var unnamed = (1, 2);
        var unnamedFirst = unnamed.Item1;
        var mixed = (1, label: "z");
        var number = mixed.Item1;
        var fromCall = Make();
        var fromCallFirst = fromCall.Item1;
        (int Item2, int Item1) swapped = (1, 2);
        var odd = swapped.Item1;
    }

    (string, int) Unknown() => ("a", 1);
}
