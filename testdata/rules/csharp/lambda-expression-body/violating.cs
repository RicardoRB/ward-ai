using System;

public class Funcs
{
    public void Run()
    {
        Func<int, int> twice = x => { return x * 2; };
        Action<string> log = s => { Console.WriteLine(s); };
    }
}
