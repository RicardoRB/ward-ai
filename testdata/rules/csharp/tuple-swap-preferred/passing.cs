public class Swapper
{
    public int Used(int a, int b)
    {
        var temp = a;
        a = b;
        b = temp;
        return temp;
    }

    public void Tuple(ref int a, ref int b)
    {
        (a, b) = (b, a);
    }

    public void Other(int a, int b, int c)
    {
        var temp = a;
        a = b;
        c = temp;
    }

    public void Calls(int[] items, int i)
    {
        var temp = items[i++];
        items[i++] = items[i];
        items[i] = temp;
    }

    public void Same(int a)
    {
        var temp = a;
        a = a;
        a = temp;
    }
}
