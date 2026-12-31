using System;

enum Mode { A }

public class Sample
{
    public void Run(string text)
    {
        var a = Enum.Parse(typeof(Mode), text);
        var b = Enum.GetNames(typeof(Mode));
    }
}
