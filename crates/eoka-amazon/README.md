# eoka-amazon

An example MCP server built on eoka: agents search Amazon and order with your
own account, and nothing else. It is not published; build it from this repo.

| Tool | What it does |
| --- | --- |
| `amazon_search` | Top 20 results: asin, title, price, rating, Prime, Sponsored |
| `amazon_prepare_order` | Buy Now on one item, stops on the final checkout page and returns the total, address, payment and delivery |
| `amazon_place_order` | Places the prepared order; needs the same asin and total back |
| `amazon_orders` | Recent orders with status |
| `amazon_sign_in` | Opens a visible window for you to sign in (or solve a captcha) |

Nothing is bought without two calls. `amazon_place_order` refuses unless the
asin and total match what `amazon_prepare_order` returned in the last 10
minutes and the checkout page still shows that total, and it never clicks
twice for one preparation. It is marked destructive, so MCP clients ask you
before each call unless you allow it.

Search and order history are fetched through Chrome's network from the open
Amazon tab and read without loading a page (about 3 ms instead of 18 ms on the
fixture shop, 14 ms instead of 45 ms for a 1 MB results page). They fall back
to loading the page when the fetch fails or Amazon answers with a sign-in or
captcha page. Ordering always uses the real checkout page.

The login lives in a persistent Chrome profile (eoka's `amazon` profile,
`~/.local/state/eoka/profiles/amazon`), so you sign in once.

## Try it

```sh
cargo build --release -p eoka-amazon
claude mcp add amazon -- "$PWD/target/release/eoka-amazon"
```

Then ask Claude to find something on Amazon. The first order step reports
you are signed out; Claude calls `amazon_sign_in`, a Chrome window opens, and
you sign in with "Keep me signed in" ticked. Later runs are headless.

`eoka-amazon --help` lists the settings: `EOKA_AMAZON_PROFILE`,
`EOKA_AMAZON_URL` (another Amazon site, such as `https://www.amazon.co.uk`) and
`EOKA_HEADLESS=0`.

The browser tests run against a local fixture shop, never amazon.com:
`cargo test -p eoka-amazon -- --ignored`.
