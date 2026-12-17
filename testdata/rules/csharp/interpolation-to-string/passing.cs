public class Texts
{
    public string Show(int count, object item)
    {
        var a = $"count {count}";
        var b = $"count {count.ToString("N")}";
        var c = count.ToString();
        return $"{item} and {a}{b}{c}";
    }

    // var a = $"{count.ToString()}";
    private string text = "{count.ToString()}";
}
