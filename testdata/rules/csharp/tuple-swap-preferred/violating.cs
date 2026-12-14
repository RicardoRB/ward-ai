public class Swapper
{
    public void Swap(ref int a, ref int b)
    {
        var temp = a;
        a = b;
        b = temp;
    }

    public void SwapItems(int[] items, int i)
    {
        int held = items[i];
        items[i] = items[i + 1];
        items[i + 1] = held;
    }
}
