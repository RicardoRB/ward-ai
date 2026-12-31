using System;

public class Joiner
{
    private static readonly string[] Names = new[] { "a", "b", "c" };

    public string Run(string x, int y)
    {
        var a = string.Join(",", Names);
        var b = Show(new int[] { y, 2 });
        var c = Show(new int[3]);
        var d = Show(new[] { y });
        var e = new[] { "a", "b" };
        return a + b + c + d + e;
    }

    private string Show(int[] values) => values.Length.ToString();

    // Show(new int[] { 1, 2 });
    private string text = "Show(new int[] { 1, 2 });";
}

public class Initializers
{
    public void Run()
    {
        Take(new List<int> { 1 });
        Take(new JArray { "2", "2" });
        Take(new Stack<string>(new List<string> { "Four", "Five" }));
    }
}

public class Once
{
    private static readonly string Joined = string.Join(",", new[] { "a", "b" });

    public static string Text { get; } = string.Concat(new[] { "c", "d" });

    static Once()
    {
        System.Console.WriteLine(string.Join(",", new[] { "e", "f" }));
    }
}
