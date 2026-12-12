using System.Text.Json;

public class Writer
{
    public string Write(object value)
    {
        return JsonSerializer.Serialize(value, new JsonSerializerOptions { WriteIndented = true });
    }

    public Foo Read(string json)
    {
        return JsonSerializer.Deserialize<Foo>(json, new JsonSerializerOptions());
    }
}

public class Foo { }
