using System.IO;
using System.Runtime.Serialization.Formatters.Binary;
using System.Text.Json;
using Newtonsoft.Json;
using Newtonsoft.Json.Serialization;

public class Loader
{
    public Order FromJson(string text)
    {
        return JsonSerializer.Deserialize<Order>(text);
    }

    public bool Reads(JsonSerializerSettings settings)
    {
        return settings.TypeNameHandling == TypeNameHandling.Auto || Check(TypeNameHandling.All);
    }

    public Order NoTypeNames(string text)
    {
        var settings = new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.None };
        return JsonConvert.DeserializeObject<Order>(text, settings);
    }

    // the settings are only used to write
    public string WriteOnly(Order order)
    {
        var settings = new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.All };
        return JsonConvert.SerializeObject(order, settings);
    }

    public string WriteInline(Order order)
    {
        return JsonConvert.SerializeObject(order, Formatting.Indented, new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.All });
    }

    public Order RoundTripPlain(Order order)
    {
        string json = JsonConvert.SerializeObject(order, new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.All });
        return JsonConvert.DeserializeObject<Order>(json);
    }

    public void WriteStream(Order order, Stream output)
    {
        var formatter = new BinaryFormatter();
        formatter.Serialize(output, order);
    }

    public Order Restricted(string text, ISerializationBinder binder)
    {
        var settings = new JsonSerializerSettings
        {
            TypeNameHandling = TypeNameHandling.Auto,
            SerializationBinder = binder
        };
        return JsonConvert.DeserializeObject<Order>(text, settings);
    }

    public Order RestrictedAssigned(string text, ISerializationBinder binder)
    {
        var settings = new JsonSerializerSettings();
        settings.TypeNameHandling = TypeNameHandling.Objects;
        settings.SerializationBinder = binder;
        return JsonConvert.DeserializeObject<Order>(text, settings);
    }

    public Order RestrictedInline(string text, ISerializationBinder binder)
    {
        return JsonConvert.DeserializeObject<Order>(text, new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.Auto, SerializationBinder = binder });
    }

    public void Comment()
    {
        // var settings = new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.All };
        // JsonConvert.DeserializeObject(text, settings);
    }

    public string Other(string text)
    {
        var settings = new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.Auto };
        return settings.ToString();
    }

    public Order Plain(string text)
    {
        var settings = new JsonSerializerSettings();
        return JsonConvert.DeserializeObject<Order>(text, settings);
    }
}

public class Options
{
    public TypeNameHandling TypeNameHandling { get; set; }

    public void Roundtrip()
    {
        this.TypeNameHandling = TypeNameHandling.Auto;
        var copy = new Options { TypeNameHandling = TypeNameHandling.All };
    }
}

public class Order
{
    public int Id { get; set; }

    private static bool Check(TypeNameHandling handling) { return false; }
}
