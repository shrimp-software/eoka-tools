# Real-world stealth run 2026-12-11T02:49:59+00:00

Runner `Linux-X64-github-hosted`, Google Chrome 158.0.8127.88, commit `518970fb4ba1`.
- eoka: eoka 0.57.0
- patchright: patchright 1.64.4
- nodriver: nodriver 0.50.99

| config | detectors passed | protected sites passed | errors |
|---|---|---|---|
| eoka/headless | 6/6 | 17/30 | 0 |
| eoka/headed | 6/6 | 17/30 | 0 |
| patchright/headless | 1/6 | 5/30 | 0 |
| patchright/headed | 4/6 | 13/30 | 0 |
| nodriver/headless | 1/6 | 6/30 | 0 |
| nodriver/headed | 5/6 | 13/30 | 0 |

## Headless vs headed

- **eoka**: passes only headed on udemy, walmart
- **eoka**: passes only headless on hermes, amazon-search
- **patchright**: passes only headed on creepjs, deviceandbrowserinfo, browserscan, udemy, lowes, ups, zara, walmart, wayfair, ssense, google-search
- **patchright**: other differences: nowsecure (blocked vs challenge)
- **nodriver**: passes only headed on creepjs, rebrowser, deviceandbrowserinfo, browserscan, udemy, lowes, ups, zara, walmart, wayfair, ssense, google-search
- **nodriver**: passes only headless on amazon-search
- **nodriver**: other differences: nowsecure (blocked vs challenge)

## Sites

| site | vendor | eoka/headless | eoka/headed | patchright/headless | patchright/headed | nodriver/headless | nodriver/headed |
|---|---|---|---|---|---|---|---|
| sannysoft | sannysoft | ✅ | ✅ | ❌ | ❌ | ❌ | ❌ |
| creepjs | creepjs | ✅ | ✅ | ❌ | ✅ | ❌ | ✅ |
| rebrowser | rebrowser | ✅ | ✅ | ❌ | ❌ | ❌ | ✅ |
| deviceandbrowserinfo | deviceandbrowserinfo | ✅ | ✅ | ❌ | ✅ | ❌ | ✅ |
| browserscan | browserscan | ✅ | ✅ | ❌ | ✅ | ❌ | ✅ |
| fingerprint-bot | fingerprint | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| scrapingcourse-cf | cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare |
| nowsecure | cloudflare | 🧩 cloudflare | 🧩 cloudflare | ⛔ cloudflare | 🧩 cloudflare | ⛔ cloudflare | 🧩 cloudflare |
| g2 | cloudflare | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| indeed | cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ generic | ⛔ cloudflare | ⛔ generic | ⛔ cloudflare |
| glassdoor | cloudflare | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 |
| crunchbase | cloudflare | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic |
| udemy | cloudflare | ⛔ cloudflare | ✅ | ⛔ cloudflare | ✅ | ⛔ cloudflare | ✅ |
| leboncoin | datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| tripadvisor | datadome | ✅ | ✅ | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| etsy | datadome | ✅ | ✅ | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| footlocker | datadome | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| hermes | datadome | ✅🧩 | 🧩 datadome | 🧩 datadome | 🧩 datadome | 🧩 datadome | 🧩 datadome |
| soundcloud | datadome | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| nike | akamai | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| homedepot | akamai | ✅ | ✅ | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 |
| lowes | akamai | ✅ | ✅ | ⛔ akamai,generic | ✅ | ⛔ akamai,generic | ✅ |
| ups | akamai | ✅ | ✅ | ▫️ 0 chars of text | ✅ | ▫️ 0 chars of text | ✅ |
| zara | akamai | ✅ | ✅ | ⛔ akamai,generic | ✅ | ⛔ akamai,generic | ✅ |
| zillow | perimeterx | ⛔ generic,perimeterx | ⛔ generic,perimeterx | ⛔ generic,perimeterx | ⛔ generic,perimeterx | ⛔ generic,perimeterx | ⛔ generic,perimeterx |
| walmart | perimeterx | ⛔ http 429 | ✅ | 🧩 perimeterx | ✅ | 🧩 perimeterx | ✅ |
| stockx | perimeterx | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 |
| wayfair | perimeterx | ✅ | ✅ | ⛔ generic,perimeterx,rate_limited | ✅ | ⛔ generic,perimeterx,rate_limited | ✅ |
| ssense | perimeterx | ✅ | ✅ | ⛔ cloudflare | ✅ | ⛔ cloudflare | ✅ |
| canadagoose | kasada | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| hyatt | kasada | ✅ | ✅ | ⛔ http 403 | ⛔ kasada,rate_limited | ⛔ http 403 | ⛔ kasada,rate_limited |
| realestate-au | kasada | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited |
| whoscored | imperva | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic |
| google-search | google | ✅ | ✅ | ⛔ generic,google | ✅ | ⛔ generic,google | ✅ |
| amazon-search | amazon | ✅ | ⛔ http 503 | ⛔ http 503 | ⛔ http 503 | ✅ | ⛔ http 503 |
| linkedin-jobs | linkedin | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

✅ pass · ❌ detector flagged · ⛔ blocked (HTTP error) · 🧩 challenge page (✅🧩 passed after a challenge) · ▫️ near-empty page · ⚠️ infrastructure error · ❔ detector result not found
