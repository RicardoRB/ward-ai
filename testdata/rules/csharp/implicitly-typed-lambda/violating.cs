using System;

class Handlers
{
    private Func<int, int> field = (int x) => x + 1;

    void Run()
    {
        Func<int, int, int> add = (int a, int b) => a + b;
        Action<string> log = (string s) => Console.WriteLine(s);
        Predicate<int> positive = static (int n) => n > 0;
        Comparison<string> byLength = (string left, string right) => left.Length - right.Length;
    }
}
