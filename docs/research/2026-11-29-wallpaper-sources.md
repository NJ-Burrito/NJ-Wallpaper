# Online wallpaper sources for NJ-Wallpaper: legal and technical research

Date: 2026-11-29. Web research only; not legal advice. "Not confirmed" = could not verify from an official page in this pass.
Context: NJ-Wallpaper is a free MIT Windows app (Rust). Planned feature: an "Online" section that browses and downloads still and animated wallpapers.

## Headline findings

1. **Pexels and Unsplash both forbid wallpaper apps in their API rules.** Pexels: "You may not copy or replicate core functionality of Pexels (including making Pexels content available as a wallpaper app)" ([Pexels API docs](https://www.pexels.com/api/documentation/)). Unsplash's guidelines give "wallpaper apps" as an example of replicating its core experience, which is not allowed ([Unsplash API guidelines](https://help.unsplash.com/en/articles/2511245-unsplash-api-guidelines)). Both are AVOID for in-app browse; link only.
2. **Pixabay's content licence names "wallpaper" as a standalone-distribution form** ([Pixabay Terms s.5](https://pixabay.com/service/terms/)). The API docs do not resolve this for wallpaper apps. Treat as LINK ONLY until Pixabay confirms in writing.
3. **Cleanest in-app candidates:** NASA APOD (public domain unless a `copyright` field is present), Wallhaven API (free, but no licence grant; images stay with their owners), Alpha Coders API (personal key, supports GIF) and Coverr (animated; free tier limits apply).
4. **Wallpaper Engine Workshop:** do not download from it. Reading the user's own already-subscribed video wallpapers locally is a grey area and has to be read-only (see section below).

## Summary table

| Source | Type | API | Auth | Licence (short) | Verdict |
|---|---|---|---|---|---|
| Wallhaven | Still | Yes, `/api/v1/` | None for SFW; free key for NSFW | No licence granted; "images remain property of their original owners" | INTEGRATE (SFW only, with caveats) |
| Unsplash | Still | Yes | Client-ID key (demo 50/h) | Unsplash licence, but API forbids wallpaper apps | AVOID in-app; LINK ONLY |
| Pexels (photos) | Still | Yes | Free key (200/h, 20k/mo) | Pexels licence, but API forbids wallpaper apps | AVOID in-app; LINK ONLY |
| Pixabay (images) | Still | Yes | Free key (100/60 s) | Pixabay licence; "wallpaper" listed under standalone distribution | LINK ONLY (ask Pixabay) |
| Bing daily image | Still | Undocumented `HPImageArchive.aspx` | None | Not public domain; third-party owners (Microsoft, Getty) | LINK ONLY (or opt-in "daily image" feature, risky) |
| NASA APOD | Still (+ some video) | Yes, `api.nasa.gov/planetary/apod` | Free key (1000/h); DEMO_KEY 30/h | NASA content public domain; APOD items with a credited owner are copyrighted | INTEGRATE (filter out `copyright` items) |
| Reddit r/wallpaper, r/wallpapers | Still | Yes, but approval required | OAuth, approval | User-posted third-party art; Reddit API terms | LINK ONLY |
| DeviantArt | Still | OAuth2 API exists | OAuth2 | Per-artist copyright, no wallpaper grant | AVOID (link only) |
| Alpha Coders (Wallpaper Abyss) | Still + GIF | Yes, `api.alphacoders.com/4.0` | Free personal key (30/min, 500/day) | Private personal non-commercial; owners keep copyright | INTEGRATE with user's own key (or LINK ONLY) |
| InterfaceLIFT | Still | None found | n/a | Not confirmed | LINK ONLY (status unclear) |
| Pexels Videos | Animated | Yes, `/v1/videos/*` | Free key | Pexels licence, but API forbids wallpaper apps | AVOID in-app; LINK ONLY |
| Pixabay Videos | Animated | Yes, `/api/videos/` | Free key | See Pixabay row | LINK ONLY (ask Pixabay) |
| Mixkit | Animated | None found | n/a | Mixkit Free licence; terms text not retrievable here | LINK ONLY |
| Coverr | Animated | Yes, `api.coverr.co` | Key via email to team@coverr.co | Coverr licence, apps allowed; free API tier needs attribution + logo | INTEGRATE (conditional; see section) |
| MoeWalls | Animated | None found | n/a | Aggregated third-party anime content; "personal, non commercial use" | LINK ONLY |
| MotionBGs | Animated | None found | n/a | Ownership not stated; DMCA page exists | LINK ONLY |
| DesktopHut | Animated | None found | n/a | Proprietary app + site; terms not confirmed | LINK ONLY |
| Wallpaper Waifu | Animated | Not confirmed | n/a | Not confirmed | LINK ONLY (not confirmed) |
| Lively Wallpaper library | Animated | None documented | n/a | Lively is GPL-3.0; gallery content licence not confirmed | LINK ONLY |
| r/LivingBackgrounds | Animated | Reddit API (approval) | OAuth, approval | User-posted third-party content | LINK ONLY |
| Steam Workshop (Wallpaper Engine, app 431960) | Animated + still | Steam Web API `QueryFiles` (metadata only) | Web API key | Subscriptions: personal, non-commercial, via Steam | AVOID download; LINK ONLY. Local import of user's own subscribed video wallpapers: grey area, see below |
| WallpaperHub | Still only | None found | n/a | "Provided for wallpaper use only"; copyright with respective owners/Microsoft | LINK ONLY |
| Videvo | Animated | None found | n/a | Attribution licence; site status unclear (may redirect to Magnific) | AVOID (status unclear) |

## Per-source notes

### Wallhaven (https://wallhaven.cc), still
- API: `GET /api/v1/search`, `/api/v1/w/<ID>`, `/api/v1/tag/<ID>`, collections. Auth: none for SFW; a key (`X-API-Key` header or `?apikey=`) is needed for NSFW and user settings; a bad key gives 401. Limit: 45 calls per minute, then 429; 24 results per page. Source: [Wallhaven API](https://wallhaven.cc/help/api).
- Licence: API is "free, provided as-is", can change without warning. Images "remain property of their original owners"; the site terms grant downloaders no licence ([Wallhaven terms](https://wallhaven.cc/terms)). The terms say nothing about bots or apps.
- Formats: JPG/PNG, up to 4K and beyond (resolution filters exist in the API). Animated: none.
- Verdict: INTEGRATE, SFW purity only, no key shipped. Show the wallhaven page link per item. Residual risk: owner copyright, same as every wallpaper site; personal use only.

### Unsplash (https://unsplash.com), still
- API at `api.unsplash.com`; Client-ID key. Demo 50 requests/h, Production 1,000/h after approval ([docs](https://unsplash.com/documentation)). Download tracking: `GET /photos/:id/download` (same docs). Hotlinking required, credit photographer and Unsplash with profile link, UTM params ([API guidelines](https://help.unsplash.com/en/articles/2511245-unsplash-api-guidelines)).
- Blocker: the guidelines say you may not replicate Unsplash's core experience, citing wallpaper apps as an example. Keys also must not be shipped in a client app (use a proxy).
- Verdict: AVOID in-app. LINK ONLY.

### Pexels photos (https://www.pexels.com), still
- Endpoints `GET /v1/search`, `/v1/curated`, `/v1/photos/:id`. Free key in `Authorization` header. 200 requests/h and 20,000/month; prominent link to Pexels and photographer credit required ([API docs](https://www.pexels.com/api/documentation/)).
- Blocker: wallpaper-app use is explicitly forbidden (quoted above). Verdict: AVOID in-app. LINK ONLY.

### Pixabay (https://pixabay.com), still and animated
- Images `GET https://pixabay.com/api/`, videos `GET https://pixabay.com/api/videos/`. Free key as `key` param. 100 requests per 60 s; responses must be cached 24 h; no permanent hotlinking of images; show users where results come from. Standard key returns images up to 1280 px; full HD and original need approved access. Video renditions: large (usually 3840x2160), medium (1920x1080), small, tiny, mp4 ([API docs](https://pixabay.com/api/docs/)).
- Licence: free, no attribution required; modification allowed; "standalone" sale or distribution without creative effort is prohibited ([licence summary](https://pixabay.com/service/license-summary/)). Terms s.5 lists "a print, wallpaper, poster" under standalone forms; s.8 bans systematic bulk copying ([terms](https://pixabay.com/service/terms/)).
- Verdict: LINK ONLY for v1. Pixabay Videos would be a strong animated source (4K mp4 via API), so ask Pixabay by email whether a free wallpaper app may use the API; integrate only with a written yes.

### Bing daily image (https://www.bing.com), still
- Undocumented endpoint used by community tools: `http://www.bing.com/HPImageArchive.aspx?format=js&idx=0&n=1&mkt=<market>` (`uhd=1` for UHD per community projects). No official docs found; a plain request broke for a KDE plugin in Jan 2025 ([KDE bug 498655](https://bugs.kde.org/show_bug.cgi?id=498655)). Max `n` reportedly 8 ([MS Q&A](https://learn.microsoft.com/en-gb/answers/questions/1473961/bing-hpimagearchive-aspx-question)).
- Licence: images are owned by Microsoft/photographers (e.g. Getty). One community project cites a Microsoft line "Use of this image is restricted to wallpaper only"; not verified at source. A Microsoft Tech Community question on legal use of Bing Wallpaper got no answer ([thread](https://techcommunity.microsoft.com/discussions/bing/legal-question-on-bing-wallpapers/4491605)).
- Verdict: LINK ONLY (Microsoft's own Bing Wallpaper app covers this). A client-side daily fetch for the user's own desktop is technically easy but the terms are not confirmed.

### NASA APOD (https://apod.nasa.gov), still (some days are video/iframe)
- Endpoint `https://api.nasa.gov/planetary/apod` with `api_key`, `date`, `count` (1 to 25 random), `start_date`/`end_date`; response has `url`, `hdurl`, `media_type`, `copyright` ([nasa/apod-api](https://github.com/nasa/apod-api)). Limits: free key 1,000/h; DEMO_KEY 30/h and 50/day per IP ([NASA API auth](https://api.nasa.gov/assets/html/authentication.html)).
- Licence: NASA content is generally not copyrighted in the US, credit NASA, no implied endorsement ([NASA media guidelines](https://www.nasa.gov/nasa-brand-center/images-and-media/)). But APOD images credited to other owners are copyrighted and NASA cannot grant permission ([APOD about](https://science.nasa.gov/apod/apod-about)). Items without a `copyright` field are generally NASA public domain ([apod-api README](https://github.com/nasa/apod-api)).
- Formats: JPEG/PNG, `hdurl` often very large (4K+).
- Verdict: INTEGRATE. Show only items with no `copyright` field and `media_type == image`; credit NASA. Free key must be per-user or proxied (1,000/h shared across all users would be risky with DEMO_KEY).

### Reddit r/wallpaper, r/wallpapers, r/LivingBackgrounds
- Reddit's Data API needs approval and OAuth; free use is described only for non-commercial personal/moderation/research use; third-party summaries say ~100 queries/min per client ([Responsible Builder Policy, via secondary sources](https://www.redditapis.com/blogs/reddit-data-api-2026)). Official terms page could not be fetched by tooling ("not confirmed"). Reports of a public-API wind-down in 2027 are unverified ([ppc.land](https://ppc.land/reddit-to-halt-public-data-api-access-in-march-2027-as-14-000-apps-register/)).
- Posted art is third-party copyright. Verdict: LINK ONLY.

### DeviantArt (https://www.deviantart.com), still
- OAuth2 API exists ([developers](https://www.deviantart.com/developers/)); API licence ([API licence](https://www.deviantart.com/about/policy/api/)) bars sublicensing/redistribution. Per-artist copyright, no wallpaper grant. Reports of weekly original-download limits are secondary ([ArchiveTeam wiki](https://wiki.archiveteam.org/index.php/DeviantArt), not confirmed).
- Verdict: AVOID; LINK ONLY.

### Alpha Coders / Wallpaper Abyss (https://wall.alphacoders.com), still + GIF
- Official API `https://api.alphacoders.com/4.0`: `/contents`, `/search`, `/random`, `/tags`, `/query-count`; `content_type` includes `wallpaper`, `mobile_wallpaper`, `avatar`, `gif`. Auth: personal key passed as `auth`. Personal tier 30/min and 500/day per user (not per key), 30 items per page, max 200 pages. Personal keys are for "personal use and open source projects"; commercial projects need a commercial key. Results are family-friendly ([API instructions](https://api.alphacoders.com/api/instructions)).
- Licence: site footer says images are for private, personal, non-commercial use; owners keep copyright (same page).
- Verdict: INTEGRATE with the user's own personal key (shared key would hit 500/day fast). GIF support makes it the only animated-ish still-site API. Not confirmed: whether bundling a developer key in an open-source app is acceptable.

### InterfaceLIFT (https://interfacelift.com), still
- No API found; no 2026 status confirmed (a web search found no shutdown news and nothing recent). Licence not confirmed. Verdict: LINK ONLY.

### Pexels Videos
- `GET /v1/videos/search`, `/v1/videos/popular`, `/v1/videos/videos/:id`; mp4 `hd`/`sd` files from 640x360 up to 4096x2160, plus HLS ([Pexels docs](https://www.pexels.com/api/documentation/)). Same wallpaper-app prohibition as photos. Verdict: AVOID in-app; LINK ONLY.

### Pixabay Videos
- See Pixabay: `https://pixabay.com/api/videos/`, up to 3840x2160 mp4. Verdict: LINK ONLY pending written permission.

### Mixkit (https://mixkit.co/free-stock-video/), animated
- No API found. Two licences: "Free" (commercial use allowed) and "Restricted" (personal only), per item ([Mixkit](https://mixkit.co/videos/)); full licence text could not be retrieved in this pass, so redistribution and app use are "not confirmed". Third-party summaries say raw clips cannot be redistributed. Verdict: LINK ONLY.

### Coverr (https://coverr.co), animated
- API base docs [api.coverr.co/docs](https://api.coverr.co/docs): `GET /videos` (`page`, `page_size`, `sort`, `query`, `filter`, `urls=true`), `GET /videos/:id`; `urls.mp4`, `urls.mp4_preview`, `urls.mp4_download`; one full-quality mp4 (no tiers yet); `PATCH /videos/:id/stats/downloads` recommended ([videos docs](https://api.coverr.co/docs/videos)). Auth: `x-api-key` header; key by emailing team@coverr.co ([auth](https://api.coverr.co/docs/auth/)). Tiers: Demo 50 req/h; Production 2,000/h needs a paid plan (per [Coverr developer pages via search](https://coverr.co/developers); the docs pages disagree on key acquisition). Videos docs state Demo keys get watermarked files.
- Licence: free personal and commercial use; apps and products allowed; no redistribution of raw files; no bulk download; free API apps must show a clickable Coverr logo and credit creator ([Coverr licence](https://coverr.co/license)). Keys must stay server-side.
- Verdict: conditional INTEGRATE. Blocker for v1: watermarked Demo files and a server-side key requirement mean a free open-source desktop app needs a Production key (paid plan) or a small proxy. Ask Coverr first; otherwise LINK ONLY.

### MoeWalls (https://moewalls.com), animated
- No API. Content is aggregated ("collected from a wide range of resources and embedded"); "All images remain property of their original owners"; "Pictures are for personal, non commercial use"; resolutions 1280x720 up to Dual 4K; DMCA process in Terms ([site](https://moewalls.com/)). Mostly anime/game IP. Verdict: LINK ONLY. No scraping.

### MotionBGs (https://www.motionbgs.com), animated
- No API; ownership/personal-use statement not found; footer: About, Privacy, DMCA, Contact; mostly "4K" labels ([site](https://www.motionbgs.com/)). Verdict: LINK ONLY.

### DesktopHut (https://www.desktophut.com), animated
- Free Microsoft Store app with ads/in-app purchases, listed as proprietary ([AlternativeTo](https://alternativeto.net/software/desktophut/about)). No API, no terms found. Verdict: LINK ONLY; it is also a competitor app.

### Wallpaper Waifu, animated
- Official site, API and terms not found in this pass. Verdict: LINK ONLY (not confirmed).

### Lively Wallpaper library (https://github.com/rocksdanister/lively)
- Lively app is GPL-3.0; supports video/GIF, web, app wallpapers; community on r/LivelyWallpaper and GitHub Discussions ([README](https://github.com/rocksdanister/lively)). A `rocksdanister/lively-gallery` repo is mentioned by a third-party page but the URL returned 404, so the gallery's existence, API and licence are not confirmed. MIT code reading data from a GPL project's index also needs care. Verdict: LINK ONLY.

### WallpaperHub (https://www.wallpaperhub.app), still only
- No API/docs on the site; "provided for wallpaper use only"; copyright with owners/Microsoft ([site](https://www.wallpaperhub.app)). Verdict: LINK ONLY.

### Videvo, animated
- Free clips use an Attribution licence ([Videvo help](https://help.videvo.net/article/28-videvo-attribution-license)); raw redistribution barred; site reportedly redirects to Magnific/Freepik video, status not confirmed. No API found. Verdict: AVOID.

## Wallpaper Engine / Steam Workshop (app 431960)

**(a) Reading the user's already-subscribed video wallpapers locally.**
- Layout (community-known, not in official docs): Workshop items are stored by Steam under `<Steam library>\steamapps\workshop\content\431960\<workshopId>\`, each with a `project.json` (fields include `title`, `type`, `file`, `preview`) and the media. For video items the folder holds the `.mp4`, `project.json` and `preview.gif`/`preview.jpg` ([macOS clone README describing the layout](https://redirect.github.com/haren724/wallpaper-player-mac)). Official help only says to use "Open in Explorer" and shows `project.json` with `title`, `type`, `workshopid` ([help](https://help.wallpaperengine.io/en/functionality/editingwallpapers.html)). Exact `type` values ("video", "scene", "web", "application") and the `file` key are from community practice: not confirmed in official docs. Steam store page: Workshop video uploads are mp4 only (search result summary; not confirmed on the page).
- Terms: Steam Subscriber Agreement s.2.A licenses content "for your personal, non-commercial use", and "Workshop Contributions are Subscriptions" that other Subscribers use with the same rights ([SSA](https://store.steampowered.com/subscriber_agreement/)). Nothing found expressly prohibits a subscriber's own local player from reading the file, but the SSA does not bless it either; s.2.G limits use to "permitted access to Steam and your Subscriptions". Wallpaper Engine's help warns that you "may need the rights from the original author(s) in order to re-publish their work".
- Recommendation: optional, read-only "Import from my Wallpaper Engine library" for `type == "video"`. Never copy, re-host, bundle, upload or list them in any shared catalogue; reference the file in place; show author/title from `project.json`; detect only on the user's own machine; tell the user rights stay with the author. Treat as a grey area; ask the Wallpaper Engine developer for a written OK before shipping it.

**(b) Browsing/downloading Workshop items without owning Wallpaper Engine: do not.**
- Steam Web API `IPublishedFileService/QueryFiles` (`GET https://api.steampowered.com/IPublishedFileService/QueryFiles/v1/`) needs only a Web API key and lists metadata ([doc](https://partner.steamgames.com/doc/webapi/IPublishedFileService)). The Web API terms cap 100,000 calls/day and forbid presenting Steam data as if from a third party ([terms](https://steamcommunity.com/dev/apiterms)). Listing metadata is therefore allowed in principle, but downloading the content is not covered: it is a Subscription obtained through Steam, per the SSA. Anonymous SteamCMD download depends on the app's Workshop settings and ownership rules ([community threads](https://steamcommunity.com/discussions/forum/1/5544461758366082860)); for 431960 it is not confirmed, and bypassing ownership would breach the SSA spirit and rights holders' copyright.
- Verdict: LINK ONLY to the Workshop (`https://steamcommunity.com/app/431960/workshop/`).

## Recommended v1 integration list (ranked)

1. **NASA APOD** (INTEGRATE): public domain for items with no `copyright` field, official free API, stable, high resolution, almost no legal risk. Use per-user free key; fall back to link when quota is out.
2. **Wallhaven** (INTEGRATE, SFW): the biggest wallpaper catalogue with a real public API, no key, 45/min. No licence grant, so show the origin link and "personal use only".
3. **Alpha Coders** (INTEGRATE, user's own key): official API with GIF support for light animated content. Personal key 500/day, so keep it opt-in (user pastes their own key).
4. **Local import from Wallpaper Engine library** (v1.1, only after the developer OK): the largest animated library the user already owns; read-only, no download.
5. **Coverr** (v1.1, conditional): the only video source with a free, app-friendly API and licence; blocked by the Demo-tier watermark and server-side key. Needs a Production key or a thin proxy.
6. **Pixabay Videos** (v2, only with written permission): best 4K mp4 API, but licence wording on "wallpaper" must be cleared.
7. Everything else: LINK ONLY from a "Find more" panel.

Not recommended: Unsplash, Pexels photos and videos (wallpaper-app prohibition), DeviantArt, Videvo, scraping MoeWalls/MotionBGs/DesktopHut.

## Communities to link (all LINK ONLY; URLs were not all fetched, patterns marked)

- Wallpaper Engine Workshop: https://steamcommunity.com/app/431960/workshop/ (seen in search results)
- Wallpaper Engine community hub and forums: https://steamcommunity.com/app/431960/discussions/ (seen in search results)
- Wallpaper Engine official help: https://help.wallpaperengine.io/ (fetched)
- Wallpaper Engine on Reddit r/wallpaperengine: https://www.reddit.com/r/wallpaperengine/ (URL pattern, not verified; Reddit could not be fetched)
- r/LivingBackgrounds (animated desktop wallpapers): https://www.reddit.com/r/LivingBackgrounds/ (seen via a mirror in search; Reddit not fetchable)
- r/wallpaper and r/wallpapers: https://www.reddit.com/r/wallpaper/ , https://www.reddit.com/r/wallpapers/ (URL pattern, not verified)
- r/LivelyWallpaper: https://www.reddit.com/r/LivelyWallpaper/ (named in the Lively README)
- Lively GitHub Discussions: https://github.com/rocksdanister/lively/discussions (named in README as GitHub Discussions)
- Wallpaper Engine Discord: not confirmed. Do not hard-code an invite URL; link to the official site or Steam hub instead.
- MoeWalls, MotionBGs, DesktopHut, Wallpaper Waifu, Wallhaven, Wallpaper Abyss: link to the home page of each as listed above.

## Open items before building

- Confirm in writing: Pixabay (wallpaper app + API), Coverr (free production key for open-source app), Alpha Coders (shared developer key), Wallpaper Engine (local import).
- Re-verify Reddit official terms; the tooling could not fetch reddit.com.
- Never ship API keys inside the MIT binary; per-user keys or a proxy.
- Show per-item credit and source link for every integrated item; save only to a user-chosen folder, never re-host.

## Update 2026-11-30 (online crew): what is integrated now, verified with real requests

- **NASA APOD:** the keyed API (`api.nasa.gov/planetary/apod`) returned a placeholder logo for every date and for `count`, hosted on `science.nasa.gov`, and answers HTTP 429 once DEMO_KEY (10/h) is used. The app reads the public feed `https://science.nasa.gov/feed/apod-basic/` instead (no key, 30 days, real `hdurl` on `assets.science.nasa.gov`). The feed gives the credit line only (copyright field repeats it), so a picture counts as public domain only when its credit names NASA-side parties and nobody else.
- **Wikimedia Commons** (`commons.wikimedia.org/w/api.php`, featured pictures, size filter in the query): licence and author per file (mostly CC BY / CC BY-SA, some public domain); the app saves them in a `.credit.txt` beside the picture.
- **NASA Image Library** (`images-api.nasa.gov/search`, no key): NASA media, generally public domain; original size is known for some items only.
- **Cleveland Museum of Art open access** (`openaccess-api.clevelandart.org`, `cc0=1`, paintings): CC0.
- **Not integrated:** Art Institute of Chicago (CC0, but its IIIF image host answers 403 to non-browser clients and caps usable sizes at 843 px); Unsplash and Pexels (their API rules forbid wallpaper apps, see above); Bing daily image (terms not confirmed).
