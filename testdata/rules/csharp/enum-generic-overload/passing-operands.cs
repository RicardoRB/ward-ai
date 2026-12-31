using System;

public class Generic<Kind>
{
    public object All() => Enum.GetValues(typeof(Kind));

    public object Names<E>() => Enum.GetNames(typeof(E));
}
