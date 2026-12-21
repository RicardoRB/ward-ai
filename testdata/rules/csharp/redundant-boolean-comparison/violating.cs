using System;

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

public record Report(string Name, bool Done)
{
    public bool? Anchored { get; init; }
    public bool Plain { get; init; }
}

public class PlainValues
{
    private bool ready;

    public bool Run(Report report, bool count)
    {
        bool local = report.Plain;
        var copy = report.Done;
        if (report.Plain == false) { return true; }
        if (report.Done != true) { return true; }
        if (local == true) { return true; }
        if (copy == false) { return true; }
        if (this.ready == true) { return true; }
        if ((count) == true) { return true; }
        if (!count == true) { return true; }
        return IsDone(report) == false;
    }

    private bool IsDone(Report report) { return report.Done; }
}

public class Switches
{
    public static bool Enabled = true;
}

public class StaticReads
{
    public bool Run(string text)
    {
        if (Switches.Enabled == false) { return true; }
        return text.Length == 0 && Switches.Enabled != true;
    }
}
