# Real-world stealth run 2026-12-06T22:45:45+00:00

Runner `Linux-X64-github-hosted`, Google Chrome 158.0.8127.88, commit `57ff95e4c3c0`.
- eoka: eoka 0.28.5
- patchright: patchright 1.64.4
- nodriver: nodriver 0.50.99

| config | detectors passed | protected sites passed | errors |
|---|---|---|---|
| eoka/headless | 5/6 | 15/30 | 1 |
| eoka/headed | 4/6 | 14/30 | 1 |
| patchright/headless | 1/6 | 5/30 | 1 |
| patchright/headed | 4/6 | 14/30 | 1 |
| nodriver/headless | 1/6 | 5/30 | 1 |
| nodriver/headed | 5/6 | 13/30 | 1 |

## Headless vs headed

- **eoka**: passes only headed on lowes
- **eoka**: passes only headless on sannysoft, tripadvisor, stockx
- **patchright**: passes only headed on creepjs, deviceandbrowserinfo, browserscan, udemy, tripadvisor, lowes, ups, zara, zillow, wayfair, ssense, google-search
- **patchright**: other differences: nowsecure (blocked vs challenge)
- **nodriver**: passes only headed on creepjs, rebrowser, deviceandbrowserinfo, browserscan, udemy, lowes, ups, zara, zillow, wayfair, ssense, google-search
- **nodriver**: other differences: nowsecure (blocked vs challenge)

## Sites

| site | vendor | eoka/headless | eoka/headed | patchright/headless | patchright/headed | nodriver/headless | nodriver/headed |
|---|---|---|---|---|---|---|---|
| sannysoft | sannysoft | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ |
| creepjs | creepjs | ❌ | ❌ | ❌ | ✅ | ❌ | ✅ |
| rebrowser | rebrowser | ✅ | ✅ | ❌ | ❌ | ❌ | ✅ |
| areyouheadless | areyouheadless | ❔ detector result not found | ❔ detector result not found | ❔ detector result not found | ❔ detector result not found | ❔ detector result not found | ❔ detector result not found |
| deviceandbrowserinfo | deviceandbrowserinfo | ✅ | ✅ | ❌ | ✅ | ❌ | ✅ |
| browserscan | browserscan | ✅ | ✅ | ❌ | ✅ | ❌ | ✅ |
| fingerprint-bot | fingerprint | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| scrapingcourse-cf | cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare |
| nowsecure | cloudflare | 🧩 cloudflare | 🧩 cloudflare | ⛔ cloudflare | 🧩 cloudflare | ⛔ cloudflare | 🧩 cloudflare |
| g2 | cloudflare | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| indeed | cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ generic | ⛔ cloudflare | ⛔ generic | ⛔ cloudflare |
| glassdoor | cloudflare | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 |
| crunchbase | cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare |
| udemy | cloudflare | ⛔ cloudflare | ⛔ cloudflare | ⛔ cloudflare | ✅ | ⛔ cloudflare | ✅ |
| leboncoin | datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| tripadvisor | datadome | ✅ | ⛔ datadome | ⛔ datadome | ✅ | ⛔ datadome | ⛔ datadome |
| etsy | datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome | ⛔ datadome |
| footlocker | datadome | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| hermes | datadome | 🧩 datadome | 🧩 datadome | 🧩 datadome | 🧩 datadome | 🧩 datadome | 🧩 datadome |
| soundcloud | datadome | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| nike | akamai | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| homedepot | akamai | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 |
| lowes | akamai | ⛔ akamai,generic | ✅ | ⛔ akamai,generic | ✅ | ⛔ akamai,generic | ✅ |
| ups | akamai | ✅ | ✅ | ▫️ 0 chars of text | ✅ | ▫️ 0 chars of text | ✅ |
| zara | akamai | ✅ | ✅ | ⛔ akamai,generic | ✅ | ⛔ akamai,generic | ✅ |
| zillow | perimeterx | ⛔ generic,perimeterx | ⛔ generic,perimeterx | ⛔ generic,perimeterx | ✅ | ⛔ generic,perimeterx | ✅ |
| walmart | perimeterx | ✅ | ✅ | 🧩 perimeterx | 🧩 perimeterx | 🧩 perimeterx | 🧩 perimeterx |
| stockx | perimeterx | ✅ | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 | ⛔ http 403 |
| wayfair | perimeterx | ✅ | ✅ | ⛔ generic,perimeterx,rate_limited | ✅ | ⛔ generic,perimeterx,rate_limited | ✅ |
| ssense | perimeterx | ✅ | ✅ | ⛔ cloudflare | ✅ | ⛔ cloudflare | ✅ |
| canadagoose | kasada | ⛔ http 404 | ⛔ http 404 | ⛔ http 404 | ⛔ http 404 | ⛔ http 404 | ⛔ http 404 |
| hyatt | kasada | ✅ | ✅ | ⛔ http 403 | ⛔ kasada,rate_limited | ⛔ http 403 | ⛔ kasada,rate_limited |
| realestate-au | kasada | ✅ | ✅ | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited | ⛔ kasada,rate_limited |
| whoscored | imperva | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic | ⛔ cloudflare,generic |
| google-search | google | ✅ | ✅ | ⛔ generic,google | ✅ | ⛔ generic,google | ✅ |
| amazon-search | amazon | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| linkedin-jobs | linkedin | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |

✅ pass · ❌ detector flagged · ⛔ blocked (HTTP error) · 🧩 challenge page (✅🧩 passed after a challenge) · ▫️ near-empty page · ⚠️ infrastructure error · ❔ detector result not found
