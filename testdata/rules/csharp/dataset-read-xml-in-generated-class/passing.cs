using System.ComponentModel;
using System.Data;
using System.Diagnostics;
using System.Xml;

namespace Shop.Data
{
    // Written by hand, not generated: no designer category on the type.
    public class HandWritten : DataSet
    {
        [DebuggerNonUserCode]
        protected override void ReadXmlSerializable(XmlReader reader)
        {
            var loaded = new DataSet();
            loaded.ReadXml(reader);
        }
    }

    [DesignerCategory("code")]
    public class NoDebuggerMark : DataSet
    {
        protected override void ReadXmlSerializable(XmlReader reader)
        {
            var loaded = new DataSet();
            loaded.ReadXml(reader);
        }
    }

    [DesignerCategory("code")]
    public class OtherMethod : DataSet
    {
        [DebuggerNonUserCode]
        public void Load(XmlReader reader)
        {
            var loaded = new DataSet();
            loaded.ReadXml(reader);
        }

        [DebuggerNonUserCode]
        protected override void ReadXmlSerializable(XmlReader reader)
        {
            var document = new XmlDocument();
            document.Load(reader);
            var other = new Reporter();
            other.ReadXml(reader);
        }
    }

    public class Reporter
    {
        public void ReadXml(XmlReader reader)
        {
        }
    }
}
