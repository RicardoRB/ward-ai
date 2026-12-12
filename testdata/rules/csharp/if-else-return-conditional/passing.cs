public class Choice
{
    public int Run(bool flag)
    {
        return flag ? 1 : 2;
    }

    public int Other(bool flag)
    {
        if (flag)
            return 1;
        return 2;
    }

    public int Third(bool flag, bool more)
    {
        if (flag)
            return 1;
        else if (more)
            return 2;
        return 3;
    }

    public void Fourth(bool flag)
    {
        if (flag)
            return;
        else
            return;
    }

    // if (flag) return 1; else return 2;
    private string text = "if (flag) return 1; else return 2;";
}
