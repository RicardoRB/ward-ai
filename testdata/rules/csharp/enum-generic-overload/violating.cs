using System;

public enum Mode { A, B }

public class Parsing
{
    public void Run(string text)
    {
        var a = Enum.Parse(typeof(Mode), text);
        var b = Enum.GetValues(typeof(Mode));
        var c = Enum.IsDefined(typeof(Mode), Mode.A);
    }
}
