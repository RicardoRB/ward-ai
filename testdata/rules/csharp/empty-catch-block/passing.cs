using System;

class Passing
{
    void Run(bool ready)
    {
        try { Work(); } catch (InvalidOperationException) { throw; }
        try { Work(); } catch (Exception e) { Console.WriteLine(e.Message); }
        try { Work(); } catch (FormatException) { /* the input is optional */ }
        try
        {
            Work();
        }
        catch (TimeoutException)
        {
            // the caller retries on the next tick
        }
        try { } finally { }
        if (ready) { }
        var text = "catch (Exception) { }";
        // catch (Exception) { }
    }

    void Work() { }
}
