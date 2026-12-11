public class A
{
    public void Run(int x)
    {
        var a = new[]
        {
            1,
            2,
        };
        var b = new { X = 1, Y = 2 };
        var c = x switch
        {
            1 => "a",
            _ => "b",
        };
        var d = new int[] { };
        int[] e = { 1, 2 };
        var text = "{\n 1,\n 2\n}";
    }
}
public enum E
{
    One,
    Two,
}
public enum F { One, Two }
// var x = new[] {
//     1
// };
