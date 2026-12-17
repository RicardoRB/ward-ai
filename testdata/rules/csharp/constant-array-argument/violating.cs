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
