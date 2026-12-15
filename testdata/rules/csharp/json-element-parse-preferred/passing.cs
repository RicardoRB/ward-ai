using System.IO;
using System.Text.Json;

public class Reader
{
    public JsonElement Read(string json, Stream stream, byte[] bytes)
    {
        using var document = JsonDocument.Parse(json);
        var a = document.RootElement;
        var b = JsonElement.Parse(json);
        var c = JsonDocument.Parse(stream).RootElement;
        var d = JsonDocument.Parse(bytes).RootElement;
        return a.ValueKind == JsonValueKind.Null ? b : a;
    }
}
