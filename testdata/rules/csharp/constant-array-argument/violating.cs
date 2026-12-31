using System;

public class Joiner
{
    public string Run()
    {
        var a = string.Join(",", new[] { "a", "b", "c" });
        var b = Show(new int[] { 1, 2, 3 });
        return a + b;
    }

    private string Show(int[] values) => values.Length.ToString();
}

public class Again
{
    private static readonly Func<string> Later = () => string.Join(",", new[] { "a", "b" }); // stays

    public static string Text => string.Concat(new[] { "c", "d" }); // stays

    static Again()
    {
        foreach (var x in Later())
        {
            string.Join(x.ToString(), new[] { "e", "f" }); // stays
        }
    }

    public Again() => string.Join(",", new[] { "g" }); // stays

    public static void Run() => string.Join(",", new[] { "h" }); // stays
}
