public class A
{
    public void Run(int a)
    {
        if (a > 0) // positive
        {
            a++;
        }
        else // other
        {
            a--;
        }
        while (a > 0) /* loop */
        {
            a--;
        }
        foreach (var x in new int[0]) // each
        {
        }
        lock (this) // guard
        {
        }
    }
}
