public class A
{
    public void Run(int a)
    {
        // positive
        if (a > 0)
        {
            // inside the block
            a++;
        }
        else
        {
            a--; // after a statement
        }
        if (a > 0) { // after the brace
            a++;
        }
        if (a > 0) /* no block */ a++;
        while (a > 0) { a--; } // after the block
        var text = "if (a) // c";
    }
}
