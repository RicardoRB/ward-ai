using System;

public class Check
{
    public bool Run(bool flag, int count, int other, Holder holder)
    {
        if (flag) { return false; }
        if (!flag) { return true; }
        if (count == 1) { return true; }
        // a logical or bitwise operator with a literal is not a comparison
        if (flag & true) { return false; }
        if (flag | false) { return false; }
        if (flag ^ true) { return false; }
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

public record Report(string Name, bool? Done)
{
    public bool? Anchored { get; init; }
    public Nullable<bool> Pinned { get; init; }
}

public class Nullables
{
    private bool? cached;

    public bool Run(Report report, bool? maybe, Nullable<bool> other, Missing.Package.Thing thing)
    {
        bool? local = report.Anchored;
        var copy = report.Anchored;
        if (report.Anchored == false) { return true; }
        if (report.Anchored != true) { return true; }
        if (false == report.Anchored) { return true; }
        if (report.Pinned == true) { return true; }
        if (report.Done == false) { return true; }
        if (maybe == true) { return true; }
        if (other != false) { return true; }
        if (local == true) { return true; }
        if (copy == false) { return true; }
        if (this.cached == true) { return true; }
        if ((maybe) == false) { return true; }
        if (thing.Ready == true) { return true; }
        if (thing.IsReady() != false) { return true; }
        return Lookup(report) == true;
    }

    private bool? Lookup(Report report) { return report.Anchored; }
}

public class MaybeSwitches
{
    public static bool? Enabled;
    public bool? Shadow;
}

public class MaybeStaticReads
{
    public bool Run(MaybeSwitches MaybeSwitches)
    {
        if (MaybeSwitchesAgain.Enabled == false) { return true; }
        if (MaybeSwitches.Enabled == false) { return true; }
        return MaybeSwitches.Shadow == true;
    }
}

public class MaybeSwitchesAgain
{
    public static bool? Enabled;
}
