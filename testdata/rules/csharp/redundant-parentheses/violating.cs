public class A
{
    private int f = (1 + 2);
    public int M(int a, int b)
    {
        int x = (a + b);
        var y = M(((a)), b);
        return (x + y);
    }
}
