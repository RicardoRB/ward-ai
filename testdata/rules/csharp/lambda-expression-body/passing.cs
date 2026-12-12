using System;

public class Funcs
{
    public void Run()
    {
        Func<int, int> twice = x => x * 2;
        Func<int, int> two = x =>
        {
            var y = x * 2;
            return y;
        };
    }

    // Func<int, int> twice = x => { return x * 2; };
    private string text = "Func<int, int> twice = x => { return x * 2; };";
}
