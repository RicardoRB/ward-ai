using System;

enum Mode { A }

public class Sample
{
    public void Run()
    {
        var a = Enum.GetValues(typeof(Mode));
    }
}
