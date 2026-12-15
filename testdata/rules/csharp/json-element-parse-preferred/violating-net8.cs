using System.Text.Json;

public class Reader
{
    public JsonElement Read(string json)
    {
        return JsonDocument.Parse(json).RootElement;
    }
}
