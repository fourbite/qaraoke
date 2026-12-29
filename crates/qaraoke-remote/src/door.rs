//! Who may ask anything at all.

use std::net::SocketAddrV4;

use crate::{code::Code, http::Request};

/// What somebody with the code came for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Visit<'a> {
    /// The page itself. It is the same for everybody.
    Page,
    /// Something of the party, with the address after the code.
    Party(&'a str),
}

pub(crate) struct Door {
    /// Where the server listens, as a browser writes it into `Host`.
    host: String,
    code: Code,
}

impl Door {
    pub fn new(address: SocketAddrV4, code: Code) -> Self {
        Self {
            host: address.to_string(),
            code,
        }
    }

    /// What a request asks for. `None` when it has no business here, and then nobody may learn why.
    pub fn let_in<'a>(&self, request: &'a Request) -> Option<Visit<'a>> {
        let (code, rest) = request.target.strip_prefix('/')?.split_once('/')?;
        // The name of another website can be made to lead to this address. The browser still sends the name.
        if !self.code.is(code) || request.only("host") != Some(&self.host) {
            return None;
        }
        // Some chats add a text behind a question mark.
        if rest.is_empty() || rest.starts_with('?') {
            return self.is_opened_by_somebody(request).then_some(Visit::Page);
        }
        self.is_from_our_page(request).then_some(Visit::Party(rest))
    }

    /// Somebody taps a link, also in a chat or on another website, which the browser then names as where they
    /// come from. That is fine for the page, which knows nothing of the party. What it is for has to be a window:
    /// another website that loads it as a script could learn whether a code is right.
    fn is_opened_by_somebody(&self, request: &Request) -> bool {
        // Older browsers do not send this one.
        let mut uses = request.all("sec-fetch-dest");
        request.method == "GET"
            && uses.all(|used_as| used_as == "document")
            && self.has_only_our_origin(request)
    }

    /// A page of another website can make a browser in this network send requests here. The browser says so.
    fn is_from_our_page(&self, request: &Request) -> bool {
        // Browsers leave the origin out when a page only reads from its own server.
        let has_origin = request.method == "GET" || request.only("origin").is_some();
        // Older browsers do not send this one.
        let is_same_site = |site: &str| matches!(site, "same-origin" | "none");
        has_origin
            && self.has_only_our_origin(request)
            && request.all("sec-fetch-site").all(is_same_site)
    }

    fn has_only_our_origin(&self, request: &Request) -> bool {
        let is_ours = |origin: &str| origin.strip_prefix("http://") == Some(&self.host);
        request.all("origin").all(is_ours)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: (&str, &str) = ("host", "192.168.1.5:4000");
    const ORIGIN: (&str, &str) = ("origin", "http://192.168.1.5:4000");

    /// What the door lets through for a request with these headers.
    /// `page` stands for the page.
    fn ask(method: &str, target: &str, headers: &[(&str, &str)]) -> Option<String> {
        let code = Code::new().unwrap();
        let door = Door::new("192.168.1.5:4000".parse().unwrap(), code);
        let target = target.replace("CODE", &code.to_string());
        let request = Request::made(method, &target, headers, b"");
        door.let_in(&request).map(|visit| match visit {
            Visit::Page => "page".to_owned(),
            Visit::Party(rest) => rest.to_owned(),
        })
    }

    #[test]
    fn the_code_goes_first() {
        let rest = Some("api/queue?a=/b".to_owned());
        assert_eq!(ask("GET", "/CODE/api/queue?a=/b", &[HOST]), rest);
        assert_eq!(ask("GET", "/CODE/", &[HOST]), Some("page".to_owned()));
        for target in [
            "/",
            "//",
            "/CODE",
            "CODE/api/queue",
            "/abcdefgh/api/queue",
            "/api/queue",
            "//CODE/api/queue",
            "/?/CODE/",
            "http://192.168.1.5:4000/CODE/",
        ] {
            assert_eq!(ask("GET", target, &[HOST]), None, "{target}");
        }
    }

    #[test]
    fn pages_of_other_websites_stay_outside() {
        let is_in = |method, headers: &[_]| ask(method, "/CODE/api/queue", headers).is_some();
        assert!(is_in("GET", &[HOST, ORIGIN]));
        assert!(is_in("GET", &[HOST, ("sec-fetch-site", "none")]));
        assert!(is_in("POST", &[HOST, ORIGIN]));
        assert!(is_in(
            "DELETE",
            &[HOST, ORIGIN, ("sec-fetch-site", "same-origin")]
        ));

        // Changing something needs an origin.
        assert!(!is_in("POST", &[HOST]));
        assert!(!is_in("DELETE", &[HOST]));
        assert!(!is_in("GET", &[]));
        assert!(!is_in("GET", &[HOST, HOST]));
        for host in ["party.example:4000", "192.168.1.5", "192.168.1.5:4001", ""] {
            assert!(!is_in("GET", &[("host", host)]), "{host}");
        }
        for origin in [
            "http://party.example",
            "https://192.168.1.5:4000",
            "http://192.168.1.5",
            "http://192.168.1.5:4000.party.example",
            "192.168.1.5:4000",
            "null",
            "",
        ] {
            assert!(!is_in("GET", &[HOST, ("origin", origin)]), "{origin}");
            assert!(!is_in("POST", &[HOST, ("origin", origin)]), "{origin}");
            assert!(!is_in("GET", &[HOST, ORIGIN, ("origin", origin)]));
        }
        for site in ["cross-site", "same-site", ""] {
            assert!(!is_in("GET", &[HOST, ("sec-fetch-site", site)]), "{site}");
        }
    }

    #[test]
    fn the_page_opens_from_a_chat_and_nothing_else_does() {
        // As a browser sends it when somebody taps a link in a chat, and one that asks for more.
        let chat = [HOST, ("sec-fetch-site", "cross-site")];
        let opened = [
            HOST,
            ("sec-fetch-site", "cross-site"),
            ("sec-fetch-mode", "navigate"),
            ("sec-fetch-dest", "document"),
        ];
        let page = Some("page".to_owned());
        for headers in [&chat[..], &opened] {
            assert_eq!(ask("GET", "/CODE/", headers), page);
            // Some chats add something of their own.
            assert_eq!(ask("GET", "/CODE/?from=chat", headers), page);
            for target in [
                "/CODE/api/queue",
                "/CODE/api/songs?search=a",
                "/CODE//",
                "/CODE/index.html",
                "/CODE/#",
                "/CODE",
                "/abcdefgh/",
                "/abcdefgh/?/CODE/",
                "/",
            ] {
                assert_eq!(ask("GET", target, headers), None, "{target}");
            }
            for method in ["POST", "DELETE", "HEAD", "OPTIONS", "get"] {
                assert_eq!(ask(method, "/CODE/", headers), None, "{method}");
            }
        }
        // Another website that puts it into a page of its own, or reads it.
        for used_as in ["iframe", "script", "empty", ""] {
            let headers = [HOST, ("sec-fetch-dest", used_as)];
            assert_eq!(ask("GET", "/CODE/", &headers), None, "{used_as}");
        }
        for origin in ["http://party.example", "null"] {
            assert_eq!(ask("GET", "/CODE/", &[HOST, ("origin", origin)]), None);
        }
        assert_eq!(ask("GET", "/CODE/", &[HOST, ORIGIN]), page);
        assert_eq!(ask("POST", "/CODE/", &[HOST, ORIGIN]), None);
        // A name that leads to our address gets no page either.
        for headers in [&[][..], &[HOST, HOST], &[("host", "party.example:4000")]] {
            assert_eq!(ask("GET", "/CODE/", headers), None);
        }
    }
}
