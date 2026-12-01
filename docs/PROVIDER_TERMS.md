# Provider integration decisions

Reviewed 2026-12-01. These are engineering integration decisions, not a transfer of third-party artwork ownership. Current terms must be rechecked before a release. The registry and PROVIDERS.md distinguish implemented adapters from credentials or browser access.

| Provider | Official reference | Decision |
| --- | --- | --- |
| Openverse | https://api.openverse.org/v1/ | Anonymous search limited to 20 results/page; preserve source, creator and license attribution. No bulk harvesting. |
| NASA | https://api.nasa.gov/ and https://www.nasa.gov/nasa-brand-center/images-and-media/ | Public image search; usage rules can differ for third-party material. Preview is not an original asset. No blanket download permission or safety rating inferred. |
| Art Institute | https://api.artic.edu/docs/ | Restrict image results to public-domain records; use documented IIIF URLs and CC0 attribution context. Metadata descriptions have separate CC BY terms. |
| Wikimedia Commons | https://www.mediawiki.org/wiki/API:Imageinfo and https://commons.wikimedia.org/wiki/Commons:Reusing_content_outside_Wikimedia | Preserve per-file license and creator; render metadata markup as text; unknown rights do not authorize a download. |
| Safebooru | https://safebooru.org/index.php?page=help&topic=dapi | Documented DAPI search with bounded pages. Preserve original artist-source links; uploader is not inferred to be creator. Unknown ratings excluded by default; unknown licenses disable downloads. |
| Wallhaven | https://wallhaven.cc/help/api | Anonymous SFW/sketchy listings supported; 24 results/page. NSFW needs an API key and is not enabled. Artwork rights remain with creators, so download permission is not inferred. |
| Internet Archive | https://archive.org/developers/bots.html and https://archive.org/advancedsearch.php | Descriptive user agent, one-second search spacing, bounded concurrency and Retry-After handling. Image item previews and source links; original files and usage rights are not guessed. |
| Met | https://metmuseum.github.io/ and https://www.metmuseum.org/policies/terms-and-conditions | Current paginated v1.1 API; follow-up public-domain object validation. Only CC0 public-domain images with real preview URLs are shown; no safety rating inferred. |
| Pinterest | https://developer.pinterest.com/docs/getting-started/set-up-authentication-and-authorization/ | Approved application, exact registered HTTPS callback and confidential exchange service. Read-only profile/boards/Pins APIs implemented; arbitrary public search and personalized feeds are not assumed. Live login remains unverified. |
| Tenor | https://support.google.com/tenor/answer/10455265 | API sunset June 30, 2026 verified. External website only. |
| Pexels | https://www.pexels.com/api/documentation/ and https://help.pexels.com/hc/en-us/articles/900005851943-I-have-a-similar-marketplace-or-photo-library-to-Pexels-can-I-use-the-API-to-add-your-images | Core image-library/wallpaper replication prohibited by current API rules. Browser only unless explicit permission is obtained. |
| Unsplash | https://help.unsplash.com/en/articles/2511245-unsplash-api-guidelines | Unofficial clients and wallpaper apps prohibited by current guidelines. Key confidentiality, hotlinking, attribution and download tracking also required. Browser only unless explicit permission is obtained. |
| Pixabay | https://pixabay.com/api/docs/ | API key, 24-hour query caching, attribution and temporary-only image hotlinking rules. Adapter remains disabled until caching/usage compliance and credentials are configured. |
| Flickr | https://www.flickr.com/services/api/ and https://www.flickr.com/services/api/misc.api_keys.html | Application key required; noncommercial use available and commercial use needs prior permission. Native adapter remains pending. |

Remaining providers still require their own current official documentation and access review. They remain disabled for native searches; a registered card is not a claim of a completed integration.
