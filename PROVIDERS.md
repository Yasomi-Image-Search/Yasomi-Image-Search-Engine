# Provider compatibility

Registry snapshot: 2026-12-02. Credential status does not mean an adapter exists. Only the native-search column describes implemented API search. Browser mode opens the provider homepage externally; it does not scrape or emulate platform features.

| Provider | Status | Native search | Features / restrictions | Last successful live API test |
| --- | --- | --- | --- | --- |
| [Pinterest](https://www.pinterest.com) | Requires developer approval | No | Approved OAuth app and separate confidential authentication service required | Not tested |
| [Tumblr](https://www.tumblr.com) | Requires API key | No | Registered application key required; native adapter pending, external browser available | Not tested |
| [Flickr (via Openverse)](https://www.flickr.com) | Openly licensed catalog | Yes | Searches Flickr images indexed by Openverse without a Flickr account | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [Pixiv](https://www.pixiv.net) | Browser only | No | No unapproved private API or session-cookie access | Not tested |
| [Safebooru](https://safebooru.org) | Experimental | Yes | Public API search; known safe ratings enforced; downloads disabled without reusable license | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [Danbooru](https://danbooru.donmai.us) | Requires account | No | Official client guidance requests an identifying Danbooru user ID; no account identity configured, external browser only | Not tested |
| [Gelbooru](https://gelbooru.com) | Requires account | No | Official DAPI account API key and user ID not configured; native adapter pending | Not tested |
| [Yande.re](https://yande.re) | Experimental | Yes | Public legacy API search; safe ratings enforced; uploader is not inferred as artist; downloads disabled without license | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [Konachan](https://konachan.com) | Experimental | Yes | Public legacy API search; safe ratings enforced; original artist sources preserved; downloads disabled without license | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [DeviantArt](https://www.deviantart.com) | Requires developer approval | No | Registered public OAuth client and S256 PKCE required; native adapter pending | Not tested |
| [ArtStation](https://www.artstation.com) | Browser only | No | Use external browser; no anti-bot bypass | Not tested |
| [GIPHY](https://giphy.com) | Requires API key | No | Not integrated: requires approved client-side requests and dedicated grid | Not tested |
| [KLIPY](https://klipy.com) | Requires API key | No | Not integrated: approved key, original-order delivery, attribution, ads and measurement compliance required | Not tested |
| [Tenor](https://tenor.com) | Browser only | No | API discontinued June 30, 2026; external website only | Not tested |
| [Imgur](https://imgur.com) | Requires developer approval | No | Approved API application needed; adapter pending | Not tested |
| [Reddit](https://www.reddit.com) | Requires developer approval | No | Authorized API access required; adapter pending | Not tested |
| [Lemmy](https://lemmy.world) | Experimental | Yes | lemmy.world API v3 instance; its terms require age 18+; image posts only; unknown rights disable downloads | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [Wallhaven](https://wallhaven.cc) | Experimental | Yes | Anonymous SFW/sketchy API search; NSFW requires a key and is not enabled; downloads disabled without license | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [Wallpaper Abyss](https://wall.alphacoders.com) | Requires API key | No | Alpha Coders v4 account API key required for arbitrary searches; native adapter pending | Not tested |
| [Unsplash](https://unsplash.com) | Browser only | No | API guidelines prohibit unofficial clients and wallpaper apps; native integration needs explicit permission | Not tested |
| [Pexels](https://www.pexels.com) | Browser only | No | API rules prohibit image-library and wallpaper app replication; native integration needs explicit permission | Not tested |
| [Pixabay](https://pixabay.com) | Requires API key | No | API integration pending credentials | Not tested |
| [500px](https://500px.com) | Browser only | No | Free public API closed in 2018; no authorized commercial integration configured | Not tested |
| [Openverse](https://openverse.org) | Experimental | Yes | Anonymous API, conservative safe filter; preserve source attribution | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [Wikimedia Commons](https://commons.wikimedia.org) | Experimental | Yes | No content rating: hidden in safe-only mode; per-file license required | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [Internet Archive](https://archive.org) | Experimental | Yes | Image-item search and preview; unrated content hidden in safe-only mode; original-file downloads not enabled | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [The Metropolitan Museum of Art](https://www.metmuseum.org) | Experimental | Yes | v1.1 paginated search; public-domain objects with images only; unrated content hidden in safe-only mode | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [Art Institute of Chicago](https://www.artic.edu) | Experimental | Yes | Public-domain images only; unrated images hidden by safe-only mode | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [Smithsonian (via Openverse)](https://www.si.edu) | Openly licensed catalog | Yes | Searches indexed images from Air and Space, American Art, and Natural History | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |
| [NASA Image and Video Library](https://images.nasa.gov) | Experimental | Yes | Unrated images hidden by safe-only mode; source usage rules apply | [2026-12-18 hosted Rust smoke](https://github.com/Yasomi-Image-Search/Yasomi-Image-Search-Engine/actions/runs/50389818946) |

## Verified official implementation references

- Openverse: https://api.openverse.org/v1/ and https://docs.openverse.org/api/
- NASA: https://api.nasa.gov/ and https://images.nasa.gov/docs/images.nasa.gov_api_docs.pdf
- Art Institute: https://api.artic.edu/docs/
- Wikimedia: https://www.mediawiki.org/wiki/API:Imageinfo and https://www.mediawiki.org/wiki/API:Search
- Pinterest OAuth prerequisites: https://developer.pinterest.com/docs/getting-started/set-up-authentication-and-authorization/
- Tenor sunset: https://support.google.com/tenor/answer/10455265
- Met v1.1 migration: https://metmuseum.github.io/

All 30 provider decisions have current official references in the terms document. Disabled native adapters still require implementation and/or authorized credentials. Native providers currently support keyword search and provider pagination; advanced filters, trending, creator profiles and account actions are not advertised as implemented. Unknown content ratings are excluded by default.

GIPHY is disabled: a future adapter must use its required client-side request flow, dedicated section, attribution and caching restrictions. No GIPHY content is mixed into the engine grid or persisted. Equivalent provider restrictions must be enforced before enabling other integrations.

See [provider terms decisions](docs/PROVIDER_TERMS.md) for all 30 official references and access restrictions. Pinterest's optional read-only account API is separate from public image search; see [authentication setup](docs/PINTEREST.md). Registry capability flags identify implemented operations, while provider status identifies configuration/access requirements.
