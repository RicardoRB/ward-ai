using System;

public class LibraryReads
{
    public bool Run(string text, bool? known)
    {
        if (string.IsNullOrEmpty(text)) { return true; }
        if (known == false) { return true; }
        return Unknown.Check(text) == false;
    }
}
