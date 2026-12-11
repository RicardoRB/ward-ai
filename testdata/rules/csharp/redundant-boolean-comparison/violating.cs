public class Check
{
    public bool Run(bool flag)
    {
        if (flag == true) { return false; }
        if (false != flag) { return true; }
        return flag == false;
    }
}
