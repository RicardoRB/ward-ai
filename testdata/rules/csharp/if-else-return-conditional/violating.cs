public class Choice
{
    public int Run(bool flag)
    {
        if (flag)
            return 1;
        else
            return 2;
    }

    public int Other(bool flag)
    {
        if (flag)
        {
            return 3;
        }
        else
        {
            return 4;
        }
    }
}
