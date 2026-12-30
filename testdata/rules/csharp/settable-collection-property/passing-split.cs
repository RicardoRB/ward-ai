using System.Collections.Generic;

public class Shipment : IShipment
{
    // The interface is in another file, so whether it declares the setter is not known.
    public List<string> Parcels { get; set; }
}
