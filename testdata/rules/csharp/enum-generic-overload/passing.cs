using System;

public enum Mode { A, B }

public class Parsing
{
    public void Run<T>(string text, Type kind)
    {
        var a = Enum.Parse<Mode>(text);
        var b = Enum.GetValues(typeof(T));
        var c = Enum.GetValues(kind);
        var d = Enum.GetValues<Mode>();
        var e = Enum.IsDefined(typeof(Mode), "A");
        var f = Enum.IsDefined(typeof(Mode), 1);
        var g = Enum.GetName(typeof(Mode), text);
    }

    // var a = Enum.Parse(typeof(Mode), text);
    private string note = "var a = Enum.Parse(typeof(Mode), text);";
}
