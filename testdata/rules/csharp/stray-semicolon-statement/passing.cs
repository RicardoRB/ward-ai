public class A
{
    public void M(int x)
    {
        while (x-- > 0) ;
        for (;;) { break; }
        // ;
        var text = ";";
        if (x > 0) { x = 1; }
    }
}
