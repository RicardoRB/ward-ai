using System.Web.Script.Serialization;

public class Json
{
    public T Read<T>(string text)
    {
        var s = new JavaScriptSerializer();
        var t = new JavaScriptSerializer(new FixedResolver());
        return s.Deserialize<T>(text);
    }

    // var s = new JavaScriptSerializer(new SimpleTypeResolver());
    private string note = "var s = new JavaScriptSerializer(new SimpleTypeResolver());";
}
