using System;
using System.Linq;
using System.Reflection;

public class LibraryCalls
{
    public bool Check(Type type, System.Collections.Generic.IList<string> errors)
    {
        var found = false;
        foreach (var method in type.GetMethods())
        {
            found = method.Name.StartsWith("g");
        }
        return found || errors.Any(m => m.EndsWith("i"));
    }
}
