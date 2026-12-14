# Price tracker (Python)

Opens each product page, reads its name, price and stock with `extract` (no
selectors: it uses the page's JSON-LD, tables and headings), appends them to
`prices.json` and prints what changed since the last run.

```sh
pip install "eoka @ git+https://github.com/shrimp-software/eoka-tools#subdirectory=clients/python"
python price_tracker.py \
  https://books.toscrape.com/catalogue/a-light-in-the-attic_1000/index.html \
  https://books.toscrape.com/catalogue/tipping-the-velvet_999/index.html \
  --below 52
```

```
A Light in the Attic                                 51.77  In stock (22 available)
Tipping the Velvet                                   53.74  In stock (20 available)
ALERT A Light in the Attic is 51.77, below 52.00: https://books.toscrape.com/catalogue/a-light-in-the-attic_1000/index.html
```

It prints an `ALERT` line and exits 1 for each price under `--below`, and
exits 2 when a page fails (blocked, redirected away from the product, or no
price found), so a cron job can mail you either:

```cron
0 8 * * * cd ~/prices && python price_tracker.py URL... --below 40
```

To track more fields, add them to `PRODUCT`: `extract` fills any JSON Schema
property it can match by name (`rating`, `brand`, `sku`, ...) and lists the
rest in `missing`.
