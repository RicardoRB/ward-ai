public class Choice
{
    private int value;

    public void Run(bool flag)
    {
        if (flag)
            value = 1;
        else
            value = 2;

        if (flag)
        {
            value = 3;
        }
        else
        {
            value = 4;
        }
    }
}
