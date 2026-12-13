public class Check
{
    public bool Run(bool flag, int count, int other, Holder holder)
    {
        if (flag) { return false; }
        if (!flag) { return true; }
        if (count == 1) { return true; }
        // if (flag == true) { return false; }
        var text = "flag == true";
        // a null-conditional access is a bool?, so the comparison is needed
        if (holder?.Flag == true) { return true; }
        if (holder?.Inner.Flag != false) { return true; }
        if (holder?.Check() == true) { return false; }
        if (true == holder?.Flag) { return false; }
        return count == other;
    }
}

public class Holder
{
    public bool Flag { get; set; }
    public Holder Inner { get; set; }
    public bool Check() { return Flag; }
}
