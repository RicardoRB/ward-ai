using MongoDB.Bson;
using MongoDB.Driver;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public BsonDocument Parse()
    {
        return BsonDocument.Parse("{ active: true }");
    }

    public object Find()
    {
        var name = Request.Query["name"];
        return Builders<BsonDocument>.Filter.Eq("name", name);
    }

    public string Show()
    {
        var filter = Request.Query["filter"];
        // BsonDocument.Parse(filter)
        return "BsonDocument.Parse(" + filter + ")";
    }
}
