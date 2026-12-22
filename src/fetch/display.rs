use super::{FetchError, Refusal::*};
use std::fmt::{self, Display, Formatter};

impl<E: Display> Display for FetchError<E> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.url)?;
        f.write_str(match &self.reason {
            Exploration(cause) => return write!(f, "was skipped during exploration ({cause:?})"),
            InvalidUrl => "is malformed or has no host",
            Scheme => "uses a scheme that is not allowed",
            Credentials => "contains a username or password",
            Port => "uses a port that is not allowed for this scheme",
            NonPublic => "has a non-public address",
            Empty => "has no resolved addresses",
            TooMany => "has more addresses than the allowed limit",
            Downgrade => "would downgrade HTTPS to HTTP",
            InvalidLocation => "returned an invalid redirect target",
            MissingLocation => "redirected without a Location header",
            RedirectLimit => "exceeded the redirect limit",
            Disallowed => "is disallowed by robots.txt",
            Robots(e) => return write!(f, "was blocked by robots.txt because {e}"),
            Status(code) => return write!(f, "returned HTTP status {code}"),
            MediaType => "did not declare a supported page media type",
            Encoding => "returned a content encoding other than identity",
            InvalidHeader => "returned an invalid or ambiguous response header",
            HeadersTooLarge => "returned headers exceeding the byte limit",
            Extract(e) => return write!(f, "could not be processed because {e}"),
            Resolve(e) => return write!(f, "could not be resolved ({e})"),
            Get(e) => return write!(f, "could not be retrieved ({e})"),
        })
    }
}
