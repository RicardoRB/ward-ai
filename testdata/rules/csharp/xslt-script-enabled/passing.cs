using System.Xml.Xsl;

public class Transforms
{
    public void Run(XslCompiledTransform transform)
    {
        var a = XsltSettings.Default;
        var b = new XsltSettings(false, false);
        var c = new XsltSettings();
        c.EnableScript = false;
    }

    // var a = XsltSettings.TrustedXslt;
    private string text = "XsltSettings.TrustedXslt";
}
