public class Check
{
    public bool Run(bool flag, int count, int other)
    {
        if (flag) { return false; }
        if (!flag) { return true; }
        if (count == 1) { return true; }
        // if (flag == true) { return false; }
        var text = "flag == true";
        return count == other;
    }
}
