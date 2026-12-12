using System.Web.Script.Serialization;

public class Json
{
    public T Read<T>(string text)
    {
        var s = new JavaScriptSerializer(new SimpleTypeResolver());
        return s.Deserialize<T>(text);
    }
}
