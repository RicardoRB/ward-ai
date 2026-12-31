public enum Mode { A, B }

public class Parsing
{
    private Mode wanted;

    public void Run(int wanted, Mode? maybe, Other.Mode other, string text)
    {
        var a = Enum.IsDefined(typeof(Mode), wanted);
        var b = Enum.IsDefined(typeof(Mode), maybe);
        var c = Enum.IsDefined(typeof(Mode), other);
        var d = Enum.IsDefined(typeof(Mode), text);
        var e = Enum.IsDefined(typeof(Mode), inherited);
        var f = Enum.IsDefined(typeof(Mode), this.wanted);
    }

    public void Later()
    {
        var copy = wanted;
        var g = Enum.IsDefined(typeof(Mode), copy);
    }
}
