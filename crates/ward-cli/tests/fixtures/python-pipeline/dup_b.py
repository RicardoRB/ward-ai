def summarise(orders, discounts, taxes):
    totals = {}
    for order in orders:
        customer = order["customer"]
        amount = order["amount"] * order["quantity"]
        if customer in discounts:
            amount = amount - amount * discounts[customer]
        if order["region"] in taxes:
            amount = amount + amount * taxes[order["region"]]
        totals[customer] = totals.get(customer, 0) + amount
    ranked = sorted(totals.items(), key=lambda item: item[1], reverse=True)
    report = []
    for position, (customer, total) in enumerate(ranked, start=1):
        report.append({"position": position, "customer": customer, "total": round(total, 2)})
    return report
