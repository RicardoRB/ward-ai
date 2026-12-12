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
