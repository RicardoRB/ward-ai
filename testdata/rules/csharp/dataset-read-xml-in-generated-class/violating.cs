using System.ComponentModel;
using System.Data;
using System.Diagnostics;
using System.Xml;

namespace Shop.Data
{
    [System.ComponentModel.DesignerCategoryAttribute("code")]
    public partial class OrdersDataSet : DataSet
    {
        [System.Diagnostics.DebuggerNonUserCodeAttribute()]
        protected override void ReadXmlSerializable(XmlReader reader)
        {
            this.Reset();
            DataSet loaded = new DataSet();
            loaded.ReadXml(reader);
            this.Merge(loaded, false, MissingSchemaAction.Add);
        }

        public class Inner
        {
            [DebuggerNonUserCode]
            protected void ReadXmlSerializable(XmlReader reader)
            {
                var table = new DataTable();
                table.ReadXml(reader);
            }
        }
    }
}
