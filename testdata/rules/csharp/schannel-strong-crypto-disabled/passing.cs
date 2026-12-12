using System;

public class Startup
{
    public void Configure()
    {
        AppContext.SetSwitch("Switch.System.Net.DontEnableSchUseStrongCrypto", false);
        AppContext.SetSwitch("Switch.Other.Setting", true);
    }

    // AppContext.SetSwitch("Switch.System.Net.DontEnableSchUseStrongCrypto", true);
    private string text = "AppContext.SetSwitch(\"Switch.System.Net.DontEnableSchUseStrongCrypto\", true);";
}
