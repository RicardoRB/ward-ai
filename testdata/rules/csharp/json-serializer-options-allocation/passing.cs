using System.Text.Json;

public class Writer
{
    private static readonly JsonSerializerOptions Options = new JsonSerializerOptions { WriteIndented = true };

    public string Write(object value)
    {
        return JsonSerializer.Serialize(value, Options);
    }

    public string Plain(object value)
    {
        return JsonSerializer.Serialize(value);
    }

    public JsonSerializerOptions Make()
    {
        return new JsonSerializerOptions();
    }

    // JsonSerializer.Serialize(value, new JsonSerializerOptions());
    private string text = "JsonSerializer.Serialize(value, new JsonSerializerOptions());";
}
