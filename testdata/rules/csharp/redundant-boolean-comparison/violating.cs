public class Check
{
    public bool Run(bool flag)
    {
        if (flag == true) { return false; }
        if (false != flag) { return true; }
        return flag == false;
    }
}
public class Other
{
    public bool Run(Holder holder)
    {
        return holder.Flag == true;
    }
}

public class Holder
{
    public bool Flag { get; set; }
}
