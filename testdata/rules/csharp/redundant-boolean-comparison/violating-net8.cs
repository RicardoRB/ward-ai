using System;

public class LibraryReads
{
    public bool Run(string text)
    {
        if (string.IsNullOrEmpty(text) == false) { return true; }
        return String.IsNullOrWhiteSpace(text) == false;
    }
}
