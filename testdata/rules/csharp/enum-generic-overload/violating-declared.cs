public enum Mode { A, B }

public class Parsing
{
    private Mode current;

    public void Run(Mode wanted, int number)
    {
        Mode chosen = Mode.A;
        var a = Enum.IsDefined(typeof(Mode), wanted);
        var b = Enum.IsDefined(typeof(Mode), chosen);
        var c = Enum.GetName(typeof(Mode), current);
        var d = Enum.IsDefined(typeof(Mode), number);
    }
}
