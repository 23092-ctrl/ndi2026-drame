"""Mémoire côté navigateur (défi « Prends tes ailes ») via Chromium + CDP.
Usage : python3 tools/mesure_navigateur.py [URL_DE_BASE]"""
import sys
from playwright.sync_api import sync_playwright

base = (sys.argv[1] if len(sys.argv) > 1 else "http://localhost:8080").rstrip("/")
pages = ["/", "/items", "/items/new", "/stats", "/memoire"]

with sync_playwright() as p:
    browser = p.chromium.launch(executable_path="/usr/bin/chromium",
                                args=["--enable-precise-memory-info", "--js-flags=--expose-gc"])
    print(f"{'page':<12}{'tas JS utilisé':>16}{'nœuds DOM':>12}{'requêtes':>10}{'octets reçus':>14}")
    for path in ["about:blank"] + pages:
        page = browser.new_page()
        cdp = page.context.new_cdp_session(page)
        cdp.send("Performance.enable")
        requests = []
        page.on("requestfinished", lambda r: requests.append(r))
        page.goto(path if path == "about:blank" else base + path, wait_until="load")
        page.evaluate("() => window.gc && window.gc()")
        m = {x["name"]: x["value"] for x in cdp.send("Performance.getMetrics")["metrics"]}
        received = sum((r.sizes()["responseBodySize"] + r.sizes()["responseHeadersSize"]) for r in requests)
        print(f"{path:<12}{m['JSHeapUsedSize'] / 1024:>13.0f} Ko{int(m['Nodes']):>12}{len(requests):>10}{received:>14}")
        page.close()
    browser.close()
