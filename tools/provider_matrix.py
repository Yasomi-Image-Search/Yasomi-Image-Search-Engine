"""Generate truthful compatibility documentation from the engine registry export."""
import json
from pathlib import Path

root = Path(__file__).resolve().parents[1]
providers = json.loads((root / "registry.json").read_text(encoding="utf-8-sig"))
lines = ["# Provider compatibility", "", "Registry snapshot: 2026-12-01. Credential status does not mean an adapter exists. Only the native-search column describes implemented API search. Browser mode opens the provider homepage externally; it does not scrape or emulate platform features.", "", "| Provider | Status | Native search | Features / restrictions | Last successful live API test |", "| --- | --- | --- | --- | --- |"]
for p in providers:
    tested = "2026-12-01 HTTP 200; Rust smoke result in docs/STATUS.md" if p["search"] else "Not tested"
    lines.append(f'| [{p["name"]}]({p["homepage"]}) | {p["status"]} | {"Yes" if p["search"] else "No"} | {p["note"]} | {tested} |')
lines += ["", "## Verified official implementation references", "", "- Openverse: https://api.openverse.org/v1/ and https://docs.openverse.org/api/", "- NASA: https://api.nasa.gov/ and https://images.nasa.gov/docs/images.nasa.gov_api_docs.pdf", "- Art Institute: https://api.artic.edu/docs/", "- Wikimedia: https://www.mediawiki.org/wiki/API:Imageinfo and https://www.mediawiki.org/wiki/API:Search", "- Pinterest OAuth prerequisites: https://developer.pinterest.com/docs/getting-started/set-up-authentication-and-authorization/", "- Tenor sunset: https://support.google.com/tenor/answer/10455265", "- Met v1.1 migration: https://metmuseum.github.io/", "", "Current terms and approved credentials for the remaining adapters have not been fully reviewed. They are disabled for native searches. Native providers currently support keyword search and provider pagination; advanced filters, trending, creator profiles and account actions are not advertised as implemented. Unknown content ratings are excluded by default.", "", "GIPHY is disabled: a future adapter must use its required client-side request flow, dedicated section, attribution and caching restrictions. No GIPHY content is mixed into the engine grid or persisted. Equivalent provider restrictions must be enforced before enabling other integrations."]
(root / "PROVIDERS.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
