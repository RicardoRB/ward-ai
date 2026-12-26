using System;

class Violating
{
    void Run()
    {
        try { Work(); } catch (InvalidOperationException) { }
        try { Work(); } catch { }
        try { Work(); }
        catch (Exception e) when (e is TimeoutException)
        {
        }
        try { Work(); } catch (FormatException) { ; }
    }

    void Work() { }
}
