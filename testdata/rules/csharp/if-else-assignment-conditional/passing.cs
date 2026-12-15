public class Choice
{
    private int value;
    private int other;

    public void Run(bool flag)
    {
        value = flag ? 1 : 2;

        if (flag)
            value = 1;
        else
            other = 2;

        if (flag)
        {
            value = 1;
            other = 1;
        }
        else
        {
            value = 2;
        }

        if (flag)
            value = 1;
    }

    // if (flag) value = 1; else value = 2;
    private string text = "if (flag) value = 1; else value = 2;";
}

public class Guarded
{
    private int value;

    public void Run(bool flag)
    {
        if (flag)
        {
            value = 1;
        }
        else
        {
#if !LEGACY
            value = 2;
#endif
        }

        if (flag)
        {
#if !LEGACY
            value = 1;
#endif
        }
        else
        {
            value = 2;
        }

        if (flag)
            value = 1;
        else
#if !LEGACY
            value = 2;
#else
            value = 3;
#endif
    }
}
