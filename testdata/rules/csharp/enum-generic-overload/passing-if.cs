using System;

enum Mode { A }

public class Sample
{
    public void Run()
    {
#if NET
        System.Console.WriteLine();
#else
        var a = Enum.GetValues(typeof(Mode));
#endif
    }
}
