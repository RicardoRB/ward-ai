using MongoDB.Bson;
using MongoDB.Driver;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public BsonDocument Parse()
    {
        var filter = Request.Query["filter"];
        return BsonDocument.Parse(filter);
    }

    public object Find()
    {
        var name = Request.Query["name"];
        return new JsonFilterDefinition<BsonDocument>("{ name: '" + name + "' }");
    }

    public object Relay()
    {
        var filter = Request.Query["filter"];
        return Build(filter);
    }

    private BsonDocument Build(string json)
    {
        return BsonDocument.Parse(json);
    }
}
