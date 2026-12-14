# Research agent (CLI)

Searches the web, opens the top results and prints each page's main content as
markdown with its link: a source pack to hand to an LLM.

```sh
./research.sh "which rust async runtime should I use" 3 > sources.md
./research.sh "which rust async runtime should I use" | llm "Answer from these sources and cite them"
```

It needs the [eoka CLI](../README.md#install) and `jq`. It searches
DuckDuckGo's HTML page; set `SEARCH_URL` to use another search page whose
results are a list of links (`extract` finds the list).

Each step is one CLI call, so an agent with the eoka skill or the `eoka-mcp`
tools (`open`, `extract`, `read`) can do the same thing by hand.
