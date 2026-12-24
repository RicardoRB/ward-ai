using System.Linq;

public union Pet(Cat, Dog);

public union Option<T>(None, Some<T>) where T : class;

[Serializable]
public partial union Length(
    Meters, // metres (rounded)
    (int, int), Feet?, int[], global::Units.Yards) : IDisposable
{
    public double Total => 0;

    public void Dispose() { }
}

public union Pairs((int, int)[], string);

public class Names
{
    public union Inner(Cat, Dog);

    union Get(int x) => default;

    int union;

    void union(int union) { var x = new union(union); }

    static int Read(object value, int[] left, int[] right)
    {
        // a union set
        (left, right) = (right, left);
        if (value is not (string?, string?)[] pairs)
        {
            return 0;
        }
        if (value is (int A,
            /* second ) */ string B)[] named) { }
        switch (value)
        {
            case (int, (int, int))[] deep:
                break;
        }
        var arm = value switch { (string, string)?[] p => 1, _ => 2 };
        var property = value is { P: (int, int)[,] x };
        var found = (from _ in left join _f in right on _ equals _f select _f).ToList();
        var typed = from int _ in left select _;
        var grouped = from a in left let _ = a + 1 select a into _ select _;
        foreach (var _ in left) { }
        return pairs.Length;
    }
}
