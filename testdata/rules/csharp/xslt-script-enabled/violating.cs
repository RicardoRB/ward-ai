using System.Xml.Xsl;

public class Transforms
{
    public void Run(XslCompiledTransform transform)
    {
        var a = XsltSettings.TrustedXslt;
        var b = new XsltSettings(true, true);
        var c = new XsltSettings();
        c.EnableScript = true;
    }
}
