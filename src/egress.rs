//! Where Sirensong's own HTTP clients may connect: the hosts it needs and no
//! others. [`crate::http`] builds every shared client with [`Guard`], which
//! refuses a connection to any other host, and with [`redirect_policy`],
//! which refuses to follow a redirect to one. Artwork goes through
//! [`artwork_url`] as well, which is stricter: only Spotify's image hosts,
//! always over HTTPS.
//!
//! librespot's own connections (the access point, the dealer, spclient, the
//! audio CDN) do not pass through here, and neither do the receivers on the
//! local network, which are private addresses. A new destination is added to
//! the lists below and to the ones in the tests, which read every URL in the
//! source and in the copy of librespot-core.

use std::fmt;
use std::future::Future;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};

use reqwest::Url;

/// Spotify's sign-in, Web API, Pathfinder and playlist service hosts.
const SPOTIFY: &[&str] = &[
    "accounts.spotify.com",
    "api.spotify.com",
    "api-partner.spotify.com",
    "spclient.wg.spotify.com",
];
/// The playlist service's regional hosts, such as `gew4-spclient.spotify.com`.
const SPCLIENT: &str = "-spclient.spotify.com";
/// Spotify's CDN, by domain: covers, avatars, mosaics, generated covers, and
/// Soloist's downloads.
const SPOTIFY_CDN: &[&str] = &["scdn.co", "spotifycdn.com"];
/// MilkDrop preset packs, fetched only when asked for. GitHub redirects an
/// archive to its download host.
const MILKDROP: &[&str] = &["github.com", "codeload.github.com"];
/// The lyrics service, only while **Lyrics from LRCLIB** is on.
const LRCLIB: &str = "lrclib.net";
/// The demo's placeholder covers, and the host they redirect to.
#[cfg(feature = "demo")]
const DEMO: &[&str] = &["picsum.photos", "fastly.picsum.photos"];

/// Telemetry hosts refused by name, whatever the lists above say.
const REFUSED: &[&str] = &[
    "speedtest.spotifycdn.com",
    "crashdump.spotify.com",
    "diagnostic-reports.spotify.com",
    "exp.wg.spotify.com",
    "widget-content.spotify.com",
    "pixel.spotify.com",
    "pixel-static.spotify.com",
];

/// Whether LRCLIB may be asked; see [`allow_lrclib`].
static LRCLIB_ALLOWED: AtomicBool = AtomicBool::new(true);

/// Follows the **Lyrics from LRCLIB** setting.
pub fn allow_lrclib(allowed: bool) {
    LRCLIB_ALLOWED.store(allowed, Ordering::Relaxed);
}

pub fn lrclib_allowed() -> bool {
    LRCLIB_ALLOWED.load(Ordering::Relaxed)
}

/// A name under Spotify's CDN, except the ones refused by name.
fn is_spotify_cdn(host: &str) -> bool {
    !REFUSED.contains(&host)
        && SPOTIFY_CDN.iter().any(|domain| {
            host.strip_suffix(domain)
                .is_some_and(|rest| rest.len() > 1 && rest.ends_with('.'))
        })
}

#[cfg(feature = "demo")]
fn is_demo(host: &str) -> bool {
    DEMO.contains(&host)
}

#[cfg(not(feature = "demo"))]
fn is_demo(_: &str) -> bool {
    false
}

/// A host name without IPv6 brackets or a trailing dot, in lower case.
fn normalized(host: &str) -> String {
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase()
}

/// This computer: what listens there sees nothing it does not already.
fn loopback(host: &str) -> bool {
    host == "localhost"
        || host
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.to_canonical().is_loopback())
}

/// Whether a shared client may connect to `host`, a normalised name.
/// `vacuum` says whether Vacuum's pictures may come from there.
fn host_allowed(host: &str, lrclib: bool, vacuum: impl Fn(&str) -> bool) -> bool {
    if loopback(host) {
        return true;
    }
    if REFUSED.contains(&host) {
        return false;
    }
    SPOTIFY.contains(&host)
        || host
            .strip_suffix(SPCLIENT)
            .is_some_and(|region| !region.is_empty() && !region.contains('.'))
        || is_spotify_cdn(host)
        || MILKDROP.contains(&host)
        || (host == LRCLIB && lrclib)
        || is_demo(host)
        || vacuum(host)
}

/// A refused connection.
#[derive(Debug)]
pub struct Refused(String);

impl fmt::Display for Refused {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "Sirensong does not connect to {}", self.0)
    }
}

impl std::error::Error for Refused {}

/// Whether a request may go to `host`: a host it needs, over HTTPS, or this
/// computer.
fn check(scheme: &str, host: Option<&str>) -> Result<(), Refused> {
    let host = normalized(host.unwrap_or_default());
    // The proxy tests speak plain HTTP to a proxy that stands in for a host.
    let secure = scheme == "https" || loopback(&host) || cfg!(test);
    if secure && host_allowed(&host, lrclib_allowed(), crate::vacuum::art::may_fetch_from) {
        Ok(())
    } else {
        log::warn!("refused a request to {host}");
        Err(Refused(host))
    }
}

/// Follows redirects only to allowed hosts, ten at most.
pub fn redirect_policy() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > 10 {
            attempt.error("too many redirects")
        } else if let Err(refused) = check(attempt.url().scheme(), attempt.url().host_str()) {
            attempt.error(refused)
        } else {
            attempt.follow()
        }
    })
}

/// Who asked for a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtSource {
    /// Spotify's answers, which may only name Spotify's image hosts.
    Spotify,
    /// Vacuum, whose pictures come from museums or from your own list.
    Vacuum,
}

/// The address to fetch a picture from: `url` over HTTPS, or an error when
/// its host is not one such a picture may come from.
pub fn artwork_url(url: &str, source: ArtSource) -> Result<String, String> {
    let refused = || format!("{url} is not a picture Sirensong fetches");
    let mut parsed = Url::parse(url).map_err(|_| refused())?;
    let host = normalized(parsed.host_str().unwrap_or_default());
    // The tests serve pictures from this computer.
    if cfg!(test) && loopback(&host) {
        return Ok(url.to_string());
    }
    let allowed = match source {
        ArtSource::Spotify => is_spotify_cdn(&host) || is_demo(&host),
        // Asked for by Vacuum: its own hosts, and Spotify's for a list of
        // your own that names some.
        ArtSource::Vacuum => crate::vacuum::art::may_fetch_from(&host) || is_spotify_cdn(&host),
    };
    let plain =
        parsed.username().is_empty() && parsed.password().is_none() && parsed.port().is_none();
    if !allowed || !plain || !matches!(parsed.scheme(), "http" | "https") {
        return Err(refused());
    }
    if parsed.scheme() == "http" {
        parsed.set_scheme("https").map_err(|()| refused())?;
        return Ok(parsed.to_string());
    }
    Ok(url.to_string())
}

/// The connection guard for a shared client, as a layer over its connector.
/// Every connection goes through it, whichever proxy carries it, and so does
/// every host a redirect leads to, because a new host needs a connection.
#[derive(Clone, Copy, Debug, Default)]
pub struct Guard;

impl<S> tower_layer::Layer<S> for Guard {
    type Service = Guarded<S>;

    fn layer(&self, inner: S) -> Guarded<S> {
        Guarded(inner)
    }
}

#[derive(Clone, Debug)]
pub struct Guarded<S>(S);

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The scheme and host of a connection, from its Debug form. reqwest hands a
/// connector its target in a type that cannot be named or read otherwise,
/// and derives `Unnameable(https://host/)` for it. Anything else is refused,
/// so a reqwest that writes it differently fails every request, and
/// the tests below, rather than letting one through.
fn target(described: &str) -> Result<(String, String), Refused> {
    described
        .split_once('(')
        .and_then(|(_, rest)| rest.strip_suffix(')'))
        .and_then(|uri| uri.parse::<http::Uri>().ok())
        .and_then(|uri| Some((uri.scheme_str()?.to_string(), uri.host()?.to_string())))
        .ok_or_else(|| Refused("an unreadable address".to_string()))
}

impl<S, T> tower_service::Service<T> for Guarded<S>
where
    S: tower_service::Service<T, Error = BoxError>,
    S::Response: Send + 'static,
    S::Future: Send + 'static,
    T: fmt::Debug,
{
    type Response = S::Response;
    type Error = BoxError;
    type Future = Pin<Box<dyn Future<Output = Result<S::Response, BoxError>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), BoxError>> {
        self.0.poll_ready(cx)
    }

    fn call(&mut self, request: T) -> Self::Future {
        let verdict =
            target(&format!("{request:?}")).and_then(|(scheme, host)| check(&scheme, Some(&host)));
        match verdict {
            Ok(()) => Box::pin(self.0.call(request)),
            Err(refused) => Box::pin(std::future::ready(Err(BoxError::from(refused)))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// Hosts this app connects to itself: each has a place in the lists above.
    const REACHED: &[&str] = &[
        "accounts.spotify.com",
        "api.spotify.com",
        "api-partner.spotify.com",
        "spclient.wg.spotify.com",
        "i.scdn.co",
        "mosaic.scdn.co",
        "lrclib.net",
        "github.com",
        "collectionapi.metmuseum.org",
        "images.metmuseum.org",
        "api.artic.edu",
        "www.artic.edu",
        "openaccess-api.clevelandart.org",
        "openaccess-cdn.clevelandart.org",
    ];
    /// The demo's placeholder covers: let through in demo builds only.
    const DEMO_HOSTS: &[&str] = &["picsum.photos"];
    /// Hosts librespot connects to, through its own clients.
    const LIBRESPOT: &[&str] = &[
        "apresolve.spotify.com",
        "clienttoken.spotify.com",
        "login5.spotify.com",
        // The CDN answers librespot's own tests parse.
        "audio-ak-spotify-com.akamaized.net",
        "audio-cf.spotifycdn.com",
        "audio-gm-off.spotifycdn.com",
        "audio4-fa.scdn.co",
    ];
    /// Opened in the browser, or only recognised in a link, never fetched.
    /// GitHub is both a link and the host of MilkDrop's preset packs.
    const LINKS: &[&str] = &[
        "archive.org",
        "developer.spotify.com",
        "open.spotify.com",
        "paolino.me",
        "play.spotify.com",
        "skins.webamp.org",
        "spotifast.rocks",
    ];
    /// Not addresses at all: an XML namespace, a storage key, and a comment.
    const NAMES: &[&str] = &["www.w3.org", "xpui.app.spotify.com", "gist.github.com"];
    /// Addresses only tests and examples name.
    const EXAMPLES: &[&str] = &[
        "127.0.0.1",
        "192.168.8.166",
        "fe80::1",
        "art.example",
        "example.com",
        "example.invalid",
        "host",
        "no",
        "open.spotify.com.evil",
        "proxy.invalid",
        "spoof.example",
        "test",
        "x",
        "x.org",
    ];

    /// The hosts of every URL in `text`, past any user name, port or path. A
    /// host worked out at run time (`https://{host}/`) is the guard's to check.
    fn url_hosts(text: &str) -> Vec<String> {
        const SCHEMES: [&str; 4] = ["https://", "http://", "wss://", "ws://"];
        let mut hosts = Vec::new();
        let mut rest = text;
        while let Some((at, scheme)) = SCHEMES
            .iter()
            .filter_map(|scheme| Some((rest.find(scheme)?, scheme)))
            .min()
        {
            rest = &rest[at + scheme.len()..];
            let end = rest
                .find(|c: char| c.is_whitespace() || "\"'`<>/?#{}|\\,;()".contains(c))
                .unwrap_or(rest.len());
            let authority = &rest[..end];
            let host = authority.rsplit('@').next().unwrap_or(authority);
            let host = match host.strip_prefix('[') {
                Some(ip) => ip.split(']').next().unwrap_or(ip),
                None => host.split(':').next().unwrap_or(host),
            };
            let host = host.trim_end_matches('.').to_ascii_lowercase();
            if !host.is_empty() {
                hosts.push(host);
            }
        }
        hosts
    }

    /// Every Rust file under `directory`.
    fn sources(directory: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files.extend(sources(&path));
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
        files
    }

    fn root(directory: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(directory)
    }

    /// A file's text. Of this one, only what ships: its tests name hosts
    /// that must be refused.
    fn read(file: &Path) -> String {
        let text = std::fs::read_to_string(file).unwrap().replace("\r\n", "\n");
        if file.ends_with("src/egress.rs") {
            text.split("#[cfg(test)]\nmod tests").next().unwrap().into()
        } else {
            text
        }
    }

    #[test]
    fn urls_in_text_give_their_hosts() {
        let text = "see https://A.Example/x, http://user@b.example:80/ and \
                    ws://[::1]:9/ `https://c.example` https://{host}/x ";
        assert_eq!(
            url_hosts(text),
            ["a.example", "b.example", "::1", "c.example"]
        );
    }

    /// A URL to a host in none of these lists is a new destination: it goes
    /// in the one that says what it is for, and, if the app connects to it,
    /// in the guard's lists too.
    #[test]
    fn every_url_in_the_source_is_to_a_known_host() {
        let known = [REACHED, DEMO_HOSTS, LIBRESPOT, LINKS, NAMES, EXAMPLES].concat();
        let mut unknown = Vec::new();
        let mut scanned = 0;
        for directory in [root("src"), root("third_party/librespot-core/src")] {
            for file in sources(&directory) {
                for host in url_hosts(&read(&file)) {
                    scanned += 1;
                    if REFUSED.contains(&host.as_str()) || !known.contains(&host.as_str()) {
                        unknown.push(format!("{}: {host}", file.display()));
                    }
                }
            }
        }
        assert!(scanned > 200, "only {scanned} URLs read");
        assert!(unknown.is_empty(), "hosts in no list: {unknown:#?}");
    }

    /// The guard lets through what the app reaches, and none of the hosts
    /// in the other lists, which it never connects to.
    #[test]
    fn the_guard_agrees_with_the_lists() {
        let museums = |host: &str| crate::vacuum::museums::HOSTS.contains(&host);
        for host in REACHED {
            assert!(host_allowed(host, true, museums), "{host} is refused");
        }
        for host in DEMO_HOSTS {
            assert_eq!(
                host_allowed(host, true, museums),
                cfg!(feature = "demo"),
                "{host}"
            );
        }
        for host in LINKS.iter().chain(LIBRESPOT).chain(NAMES) {
            // librespot's CDN shares its domains with the covers.
            assert!(
                is_spotify_cdn(host) || !host_allowed(host, true, museums),
                "{host} is let through"
            );
        }
    }

    #[test]
    fn the_guard_knows_look_alikes_and_follows_the_settings() {
        let none = |_: &str| false;
        for host in [
            "i.scdn.co",
            "image-cdn-ak.spotifycdn.com",
            "soloist-builds.spotifycdn.com",
            "gew4-spclient.spotify.com",
            "codeload.github.com",
            "localhost",
            "127.0.0.1",
            "::1",
        ] {
            assert!(host_allowed(host, true, none), "{host}");
        }
        for host in [
            "scdn.co",
            "evil-scdn.co",
            "i.scdn.co.evil.example",
            "-spclient.spotify.com",
            "a.b-spclient.spotify.com",
            "speedtest.spotifycdn.com",
            "pixel.spotify.com",
            "crashdump.spotify.com",
            "api.github.com",
            "192.168.1.10",
            "8.8.8.8",
            "::ffff:8.8.8.8",
            "example.com",
            "",
        ] {
            assert!(!host_allowed(host, true, none), "{host}");
        }
        assert!(!host_allowed("lrclib.net", false, none));
        assert!(host_allowed("lrclib.net", true, none));
        assert!(!host_allowed("api.artic.edu", true, none));
    }

    /// Names reqwest writes its target as: should it change, the guard
    /// refuses rather than letting anything through.
    #[test]
    fn a_target_is_read_from_its_debug_form() {
        let read = |text: &str| target(text).ok();
        assert_eq!(
            read("Unnameable(https://i.scdn.co/)"),
            Some(("https".into(), "i.scdn.co".into()))
        );
        assert_eq!(
            read("Unnameable(http://[::1]:8080/)"),
            Some(("http".into(), "[::1]".into()))
        );
        for unreadable in [
            "",
            "Unnameable",
            "Unnameable(i.scdn.co)",
            "https://i.scdn.co/",
        ] {
            assert_eq!(read(unreadable), None, "{unreadable}");
        }
    }

    #[test]
    fn artwork_comes_over_https_from_spotifys_image_hosts_only() {
        let spotify = |url: &str| artwork_url(url, ArtSource::Spotify);
        for (given, asked) in [
            (
                "https://i.scdn.co/image/ab67",
                "https://i.scdn.co/image/ab67",
            ),
            (
                "http://i.scdn.co/image/ab67",
                "https://i.scdn.co/image/ab67",
            ),
            (
                "http://image-cdn-fa.spotifycdn.com/image/a?b=1",
                "https://image-cdn-fa.spotifycdn.com/image/a?b=1",
            ),
        ] {
            assert_eq!(spotify(given).as_deref(), Ok(asked));
        }
        for refused in [
            "https://platform-lookaside.fbsbx.com/platform/profilepic/?asid=1",
            "https://scontent.xx.fbcdn.net/v/a.jpg",
            "https://i.scdn.co.evil.example/image/a",
            "https://user@i.scdn.co/image/a",
            "https://i.scdn.co:8443/image/a",
            "ftp://i.scdn.co/image/a",
            "http://example.com/a.jpg",
            "https://speedtest.spotifycdn.com/a",
            "https://images.metmuseum.org/a.jpg",
            "not a url",
        ] {
            assert!(spotify(refused).is_err(), "{refused}");
        }
    }

    /// A host no client may reach answers with the guard's refusal, whatever
    /// the client's kind, and a redirect to one is not followed.
    #[tokio::test]
    async fn the_shared_clients_refuse_other_hosts_and_redirects_to_them() {
        use std::io::{Read, Write};
        let proxy = crate::settings::ProxyConfig::Off;
        let http = crate::http::build_client(&proxy).unwrap();
        let direct = http
            .get("http://example.invalid/")
            .send()
            .await
            .unwrap_err();
        assert!(
            format!("{direct:?}").contains("Refused"),
            "the guard has to answer, not the resolver: {direct:?}"
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = stream.read(&mut [0; 2048]);
                stream
                    .write_all(
                        b"HTTP/1.1 302 Found\r\nLocation: https://example.invalid/x\r\n\
                          Content-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .unwrap();
            }
        });
        let url = format!("http://{address}/");
        let redirected = http.get(&url).send().await.unwrap_err();
        assert!(
            redirected.is_redirect() && format!("{redirected:?}").contains("Refused"),
            "{redirected:?}"
        );
        let redirected = tokio::task::spawn_blocking(move || {
            crate::http::build_blocking(&proxy, std::time::Duration::from_secs(5))
                .unwrap()
                .get(url)
                .send()
                .unwrap_err()
        })
        .await
        .unwrap();
        assert!(
            format!("{redirected:?}").contains("Refused"),
            "{redirected:?}"
        );
        server.join().unwrap();
    }

    /// A proxy is no way round the guard: it never hears of a refused host.
    #[tokio::test]
    async fn a_proxy_never_hears_of_a_refused_host() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        for mode in [
            crate::settings::ProxyMode::Http,
            crate::settings::ProxyMode::Socks,
        ] {
            let settings = crate::settings::Settings {
                proxy_mode: mode,
                proxy_host: address.ip().to_string(),
                proxy_port: address.port().to_string(),
                ..Default::default()
            };
            let http = crate::http::build_client(&settings.proxy_config().unwrap()).unwrap();
            for url in ["http://example.invalid/", "https://example.invalid/"] {
                let error = http.get(url).send().await.unwrap_err();
                assert!(format!("{error:?}").contains("Refused"), "{error:?}");
            }
        }
        assert!(listener.accept().is_err(), "the proxy was contacted");
    }

    /// Only the shared builders make a client the app ships with, so each
    /// has the guard. The exceptions speak to a receiver on the local network.
    #[test]
    fn clients_are_made_by_the_shared_builders() {
        // The number of clients each file may make, by its place under src.
        const MAKES: &[(&str, usize)] = &[("http.rs", 2), ("backend.rs", 1), ("zeroconf.rs", 1)];
        for file in sources(&root("src")) {
            let name = file.strip_prefix(root("src")).unwrap().to_path_buf();
            if name.ends_with("tests.rs") {
                continue;
            }
            let text = read(&file);
            let shipped = text.split("#[cfg(test)]\nmod ").next().unwrap();
            let made: usize = [
                "reqwest::Client::builder",
                "reqwest::Client::new",
                "reqwest::blocking::Client::builder",
                "reqwest::blocking::Client::new",
                "reqwest::ClientBuilder::new",
                "reqwest::get(",
                "reqwest::blocking::get(",
            ]
            .iter()
            .map(|call| shipped.matches(call).count())
            .sum();
            let allowed = MAKES
                .iter()
                .find(|(place, _)| Path::new(place) == name)
                .map_or(0, |(_, count)| *count);
            assert!(
                made <= allowed,
                "{} makes {made} clients, {allowed} allowed",
                name.display()
            );
        }
    }
}
