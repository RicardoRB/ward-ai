using System.Collections.Generic;

public class Names
{
    public string One() => nameof(List<>);

    public string Two() => nameof(Names);

    public string Three() => nameof(Names.One);

    public string Four() => Plain<int>();

    private string Plain<T>() => typeof(T).Name;
}
