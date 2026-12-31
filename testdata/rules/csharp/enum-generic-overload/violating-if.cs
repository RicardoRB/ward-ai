using System;

enum Mode { A }

public class Sample
{
    public void Run()
    {
#if NET
        var a = Enum.GetValues(typeof(Mode));
#else
        var a = Enum.GetValues(typeof(Mode));
#endif
        var a = Enum.GetValues(typeof(Mode));
    }
}
