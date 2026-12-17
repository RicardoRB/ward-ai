using System;

public class Maths
{
    public int Run()
    {
        Func<int, int> twice = x => x * 2;
        Action log = delegate { Console.WriteLine("log"); };
        var inc = (int x) => x + 1;
        return twice(1) + inc(2);
    }
}
