using System.Web.Configuration;

public class Setup
{
    public void Run(HttpRuntimeSection section)
    {
        section.EnableHeaderChecking = true;
        section.OtherSetting = false;
    }

    // section.EnableHeaderChecking = false;
    private string text = "section.EnableHeaderChecking = false;";
}
