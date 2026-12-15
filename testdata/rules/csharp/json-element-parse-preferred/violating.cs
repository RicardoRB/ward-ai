using System.Text.Json;

public class Reader
{
    public JsonElement Read(string json, JsonDocumentOptions options)
    {
        var first = JsonDocument.Parse(json).RootElement;
        var second = JsonDocument.Parse(json, options).RootElement;
        return JsonDocument.Parse(json).RootElement.GetProperty("a");
    }
}
