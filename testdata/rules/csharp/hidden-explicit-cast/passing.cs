using System.Collections.Generic;
using System.Linq;

class Fine
{
    void Run(List<object> items, List<string> names, object[] array, IList<Fine> fines, dynamic loose)
    {
        foreach (object item in items) { }
        foreach (var item in items) { }
        foreach (dynamic item in items) { }
        foreach (string item in items.Cast<string>()) { }
        foreach (string name in names) { }
        foreach (object name in names) { }
        foreach (Fine fine in fines) { }
        foreach (object[] chunk in new List<object[]>()) { }
        foreach (string text in loose) { }
        foreach (string unknown in Missing.Items) { }
    }
}
