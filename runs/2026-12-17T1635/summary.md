# Real-world stealth run 2026-12-17T15:55:15+00:00

Runner `Linux-X64-github-hosted`, Google Chrome 159.0.8154.58, commit `9d690cf4480b`.
- eoka: eoka 0.64.0
- patchright: patchright 1.64.4
- nodriver: nodriver 0.50.99

| config | detectors passed | protected sites passed | errors |
|---|---|---|---|
| eoka/headless | 5/6 | 14/30 | 0 |
| eoka/headed | 6/6 | 12/30 | 0 |
| patchright/headless | 1/6 | 6/30 | 0 |
| patchright/headed | 4/6 | 12/30 | 0 |
| nodriver/headless | 1/6 | 5/30 | 0 |
| nodriver/headed | 5/6 | 10/30 | 0 |

## Headless vs headed

- **eoka**: passes only headed on sannysoft
- **eoka**: passes only headless on g2, whoscored
- **patchright**: passes only headed on creepjs, deviceandbrowserinfo, browserscan, udemy, ups, walmart, ssense, whoscored, google-search
- **patchright**: other differences: nowsecure (blocked vs challenge)
- **nodriver**: passes only headed on creepjs, rebrowser, deviceandbrowserinfo, browserscan, ups, walmart, ssense, google-search, amazon-search
- **nodriver**: other differences: nowsecure (blocked vs challenge)

## Sites

| site | vendor | eoka/headless | eoka/headed | patchright/headless | patchright/headed | nodriver/headless | nodriver/headed |
|---|---|---|---|---|---|---|---|
| sannysoft | sannysoft | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ |
| creepjs | creepjs | ✅ | ✅ | ❌ | ✅ | ❌ | ✅ |
| rebrowser | rebrowser | ✅ | ✅ | ❌ | ❌ | ❌ | ✅ |
| deviceandbrowserinfo | deviceandbrowserinfo | ✅ | ✅ | ❌ | ✅ | ❌ | ✅ |
| browserscan | browserscan | ✅ | ✅ | ❌ | ✅ | ❌ | ✅ |
| fingerprint-bot | fingerprint | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| scrapingcourse-cf | cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare |
| nowsecure | cloudflare | 🧩 cloudflare | 🧩 cloudflare | ⛔ cloudflare | 🧩 cloudflare | ⛔ cloudflare | 🧩 cloudflare |
| g2 | cloudflare | ✅ | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| indeed | cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ generic | ⛔ cloudflare | ⛔ generic | ⛔ cloudflare |
| glassdoor | cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare |
| crunchbase | cloudflare | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic |
| udemy | cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ✅ | ⛔ cloudflare | ⛔ cloudflare |
| leboncoin | datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| tripadvisor | datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| etsy | datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| footlocker | datadome | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| hermes | datadome | 🧩 datadome | 🧩 datadome | 🧩 datadome | 🧩 datadome | 🧩 datadome | 🧩 datadome |
| soundcloud | datadome | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| nike | akamai | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| homedepot | akamai | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 |
| lowes | akamai | ⛔ akamai,generic | ⛔ akamai,generic | ⛔ akamai,generic | ⛔ akamai,generic | ⛔ akamai,generic | ⛔ akamai,generic |
| ups | akamai | ✅ | ✅ | ▫️ 0 chars of text | ✅ | ▫️ 0 chars of text | ✅ |
| zara | akamai | ⛔ akamai,generic | ⛔ akamai,generic | ⛔ akamai,generic | ⛔ akamai,generic | ⛔ akamai,generic | ⛔ akamai,generic |
| zillow | perimeterx | ✅ | ✅ | ⛔ generic,perimeterx | ⛔ generic,perimeterx | ⛔ generic,perimeterx | ⛔ generic,perimeterx |
| walmart | perimeterx | ✅ | ✅ | 🧩 perimeterx | ✅ | 🧩 perimeterx | ✅ |
| stockx | perimeterx | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 |
| wayfair | perimeterx | ⛔ generic,perimeterx,rate_limited | ⛔ generic,perimeterx,rate_limited | ⛔ generic,perimeterx,rate_limited | ⛔ generic,perimeterx,rate_limited | ⛔ generic,perimeterx,rate_limited | ⛔ generic,perimeterx,rate_limited |
| ssense | perimeterx | ✅ | ✅ | ⛔ cloudflare | ✅ | ⛔ cloudflare | ✅ |
| canadagoose | kasada | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| hyatt | kasada | ✅ | ✅ | ⛔ http 403 | ⛔ kasada,rate_limited | ⛔ http 403 | ⛔ kasada,rate_limited |
| realestate-au | kasada | ✅ | ✅ | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited |
| whoscored | imperva | ✅ | ⛔ cloudflare | ⛔ cloudflare,generic | ✅ | ⛔ cloudflare,generic | ⛔ cloudflare |
| google-search | google | ✅ | ✅ | ⛔ generic,google | ✅ | ⛔ generic,google | ✅ |
| amazon-search | amazon | ⛔ http 503 | ⛔ http 503 | ✅ | ✅ | ⛔ http 503 | ✅ |
| linkedin-jobs | linkedin | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

✅ pass · ❌ detector flagged · ⛔ blocked (HTTP error) · 🧩 challenge page (✅🧩 passed after a challenge) · ▫️ near-empty page · ⚠️ infrastructure error · ❔ detector result not found
