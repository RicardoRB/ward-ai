public class Texts
{
    public string Show(int count, object item)
    {
        var a = $"count {count.ToString()}";
        return $"{item.ToString()} and {a}";
    }
}
