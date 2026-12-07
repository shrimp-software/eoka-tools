import re

CLOUDFLARE_TITLES = ("just a moment", "attention required! | cloudflare", "one more step")
GENERIC_BLOCK_TEXT = (
    "access denied",
    "are you a robot",
    "are you a human",
    "verify you are human",
    "verify you are a human",
    "unusual traffic",
    "you have been blocked",
    "request unsuccessful",
    "please enable js and disable any ad blocker",
    "pardon our interruption",
    "press & hold",
    "press and hold",
    "access to this page has been denied",
    "something about your browser made us think you were a bot",
    "enter the characters you see below",
    "to discuss automated access to amazon data",
)
MIN_TEXT = 400


def _has(snapshot, *needles):
    markers = set(snapshot.get("markers") or [])
    return any(n in markers for n in needles)


def _frames(snapshot, needle):
    return any(needle in (f or "") for f in snapshot.get("frames") or [])


def block_signals(snapshot):
    title = (snapshot.get("title") or "").strip().lower()
    text = (snapshot.get("text") or "").lower()
    url = (snapshot.get("url") or "").lower()
    status = snapshot.get("status") or 0
    short = (snapshot.get("text_length") or 0) < 2500
    signals = []
    if title.startswith(CLOUDFLARE_TITLES) or _has(snapshot, "cf-chl", "_cf_chl_opt", "cf-error-details"):
        signals.append("cloudflare")
    if _frames(snapshot, "challenges.cloudflare.com") and ("verify you are human" in text or short):
        signals.append("cloudflare")
    if _frames(snapshot, "captcha-delivery.com") or (status == 403 and _has(snapshot, "datadome", "captcha-delivery.com")):
        signals.append("datadome")
    if _has(snapshot, "px-captcha") or "press & hold" in text:
        signals.append("perimeterx")
    if (title == "access denied" and "reference #" in text) or _has(snapshot, "errors.edgesuite.net", "sec-if-cpt"):
        signals.append("akamai")
    if _has(snapshot, "KPSDK") and short and status in (429, 0) and (snapshot.get("text_length") or 0) < 200:
        signals.append("kasada")
    if status == 429 and (snapshot.get("text_length") or 0) < 200:
        signals.append("rate_limited")
    if _has(snapshot, "_Incapsula_Resource") and short:
        signals.append("imperva")
    if "/sorry/" in url and "google." in url:
        signals.append("google")
    if _has(snapshot, "validateCaptcha", "opfcaptcha") and short:
        signals.append("amazon")
    if short and any(phrase in text for phrase in GENERIC_BLOCK_TEXT):
        signals.append("generic")
    if short and title in ("access denied", "403 forbidden", "forbidden"):
        signals.append("generic")
    return sorted(set(signals))


def classify_protected(snapshot, site=None):
    if not snapshot:
        return {"verdict": "error", "reason": "no snapshot"}
    status = snapshot.get("status") or 0
    signals = block_signals(snapshot)
    length = snapshot.get("text_length") or 0
    minimum = (site or {}).get("min_text", MIN_TEXT)
    if signals:
        verdict = "blocked" if status >= 400 else "challenge"
        return {"verdict": verdict, "reason": ",".join(signals), "signals": signals}
    if status >= 400:
        return {"verdict": "blocked", "reason": f"http {status}", "signals": []}
    if length < minimum:
        return {"verdict": "empty", "reason": f"{length} chars of text", "signals": []}
    return {"verdict": "pass", "reason": "", "signals": []}


def _pct(pattern, text):
    match = re.search(pattern, text, re.IGNORECASE)
    return int(match.group(1)) if match else None


def detector_sannysoft(snapshot):
    counts = snapshot.get("sannysoft") or {}
    failed = counts.get("failed")
    passed = counts.get("passed")
    if not passed:
        return None
    return {"verdict": "pass" if failed == 0 else "fail", "score": {"passed": passed, "failed": failed, "warn": counts.get("warn"), "failed_rows": counts.get("failed_rows") or []}}


def detector_creepjs(snapshot):
    text = snapshot.get("text") or ""
    like = _pct(r"(\d+)%\s*like headless", text)
    headless = _pct(r"(\d+)%\s*headless", text.replace("like headless", "like_headless"))
    stealth = _pct(r"(\d+)%\s*stealth", text)
    if like is None and headless is None and stealth is None:
        return None
    creep = snapshot.get("creepjs") or {}
    lies = creep.get("lies")
    ok = (headless or 0) == 0 and (stealth or 0) == 0 and (lies or 0) == 0
    score = {"like_headless": like, "headless": headless, "stealth": stealth, "lies": lies, "lie_apis": creep.get("lie_apis") or []}
    return {"verdict": "pass" if ok else "fail", "score": score}


def detector_rebrowser(snapshot):
    text = snapshot.get("text") or ""
    red = text.count("\U0001F534")
    green = text.count("\U0001F7E2")
    if red + green == 0:
        return None
    return {"verdict": "pass" if red == 0 else "fail", "score": {"red": red, "green": green}}


def detector_areyouheadless(snapshot):
    text = (snapshot.get("text") or "").lower()
    if "you are not chrome headless" in text:
        return {"verdict": "pass", "score": {}}
    if "you are chrome headless" in text:
        return {"verdict": "fail", "score": {}}
    return None


def detector_deviceandbrowserinfo(snapshot):
    text = (snapshot.get("text") or "").lower()
    if "you are human" in text:
        return {"verdict": "pass", "score": {}}
    if "you are a bot" in text:
        return {"verdict": "fail", "score": {}}
    return None


def detector_browserscan(snapshot):
    text = snapshot.get("text") or ""
    match = re.search(r"test results?\s*:?\s*(normal|robot|bot)", text, re.IGNORECASE)
    if not match:
        return None
    return {"verdict": "pass" if match.group(1).lower() == "normal" else "fail", "score": {"result": match.group(1)}}


def detector_fingerprint(snapshot):
    text = (snapshot.get("text") or "").lower()
    if "you are not a bot" in text or "not detected" in text:
        return {"verdict": "pass", "score": {}}
    if "bad bot" in text or "you are a bot" in text or "bot detected" in text:
        return {"verdict": "fail", "score": {}}
    return None


DETECTORS = {
    "sannysoft": detector_sannysoft,
    "creepjs": detector_creepjs,
    "rebrowser": detector_rebrowser,
    "areyouheadless": detector_areyouheadless,
    "deviceandbrowserinfo": detector_deviceandbrowserinfo,
    "browserscan": detector_browserscan,
    "fingerprint": detector_fingerprint,
}


def classify_detector(snapshot, site):
    if not snapshot:
        return {"verdict": "error", "reason": "no snapshot"}
    signals = block_signals(snapshot)
    if signals:
        return {"verdict": "challenge", "reason": ",".join(signals), "signals": signals}
    result = DETECTORS[site["detector"]](snapshot)
    if result is None:
        return {"verdict": "unreadable", "reason": "detector result not found"}
    return {"verdict": result["verdict"], "reason": "", "score": result["score"]}


def classify(snapshot, site):
    if site.get("detector"):
        return classify_detector(snapshot, site)
    return classify_protected(snapshot, site)


def settled(result, site):
    if site.get("detector"):
        return result["verdict"] in ("pass", "fail")
    return result["verdict"] == "pass"


def counts_as_pass(result):
    return result.get("verdict") == "pass"


def counts_as_scored(result):
    return result.get("verdict") not in ("error", "unreadable")
