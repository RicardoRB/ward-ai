public class A
{
    public void Run(int x)
    {
        var a = new[]
        {
            1,
            2
        };
        var b = new
        {
            X = 1,
            Y = 2
        };
        var c = x switch
        {
            1 => "a",
            _ => "b"
        };
    }
}
public enum E
{
    One,
    Two
}
