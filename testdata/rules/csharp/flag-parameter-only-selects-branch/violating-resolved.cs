using System;
using Acme.Util;
using static Acme.Util.Imported;

namespace Acme.Util
{
    public class Writer
    {
        public void Over(bool quick) { if (quick) { Console.WriteLine(); } }
        public void Over(int first, int second) { }
        public void Guard(bool strict, int n) { if (strict && n > 0) { Console.WriteLine(); } }
        public void Either(bool loud, int n) { if ((n > 0 || !loud) && n < 9) { Console.WriteLine(); } }
        public void Maybe(bool deep) { if (deep) { Console.WriteLine(); } }
        public static void Flush(bool hard) { if (hard) { Console.WriteLine(); } }
    }

    public class Built
    {
        public Built(bool verbose) { if (verbose) { Console.WriteLine(); } }
    }

    public class Targeted
    {
        public Targeted(bool wide) { if (wide) { Console.WriteLine(); } }
    }

    public class Based
    {
        public Based(bool tall) { if (tall) { Console.WriteLine(); } }
    }

    public class Child : Based
    {
        public Child() : base(true) { }
    }

    public class Imported
    {
        public static void Sweep(bool all) { if (all) { Console.WriteLine(); } }
    }

    public class Twin
    {
        public void Go(bool fast) { if (fast) { Console.WriteLine(); } }
    }
}

namespace Acme.Other
{
    public class Twin
    {
        public void Go(bool fast) { if (fast) { Console.WriteLine(); } }
    }
}

namespace Acme.App
{
    public class Caller
    {
        private readonly Writer? writer;

        public void Run(Writer given, Twin twin, int n)
        {
            given.Over(true);
            given.Guard(true, n);
            given.Either(false, n);
            writer?.Maybe(true);
            Acme.Util.Writer.Flush(true);
            var built = new Built(true);
            Targeted targeted = new(false);
            Sweep(true);
            twin.Go(true);
        }
    }
}
