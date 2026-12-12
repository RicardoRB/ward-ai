using System;

public class Context
{
    [ThreadStatic]
    private int counter;

    [ThreadStatic] public string Name;
}
