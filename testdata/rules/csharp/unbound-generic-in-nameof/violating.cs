using System.Collections.Generic;

public class Names
{
    public string One() => nameof(List<int>);

    public string Two() => nameof(Dictionary<string, int>);
}
