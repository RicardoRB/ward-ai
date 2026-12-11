using System.IO;
using System.Runtime.Serialization.Formatters.Binary;
using System.Web.UI;
using Newtonsoft.Json;

public class Loader
{
    public object FromStream(Stream input)
    {
        var formatter = new BinaryFormatter();
        return formatter.Deserialize(input);
    }

    public object FromChain(Stream input)
    {
        return new BinaryFormatter().Deserialize(input);
    }

    public object FromState(string state)
    {
        LosFormatter los = new LosFormatter();
        return los.Deserialize(state);
    }

    public object FromJson(string text)
    {
        var settings = new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.Auto };
        return JsonConvert.DeserializeObject(text, settings);
    }

    public Order InlineSettings(string text)
    {
        return JsonConvert.DeserializeObject<Order>(text, new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.Objects });
    }

    public Order Assigned(string text)
    {
        var settings = new JsonSerializerSettings();
        settings.TypeNameHandling = TypeNameHandling.All;
        return JsonConvert.DeserializeObject<Order>(text, settings);
    }

    public Order FromReader(JsonReader reader)
    {
        var serializer = new JsonSerializer();
        serializer.TypeNameHandling = TypeNameHandling.Arrays;
        return serializer.Deserialize<Order>(reader);
    }

    public void Populated(string text, Order target)
    {
        JsonConvert.PopulateObject(text, target, new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.Arrays });
    }
}

public class Order
{
    public int Id { get; set; }
}
