mod common;

use kora_feed::address::FeedAddress;

fn address(input: &str) -> FeedAddress {
    FeedAddress::parse(input).unwrap_or_else(|error| panic!("{input:?}: {error}"))
}

mod equivalence {
    use super::address;

    #[test]
    fn same_feed_in_different_forms_is_equivalent() {
        let base = address("https://feeds.example.com/show/rss");
        for variant in [
            "https://FEEDS.Example.COM/show/rss",
            "https://feeds.example.com:443/show/rss",
            "https://feeds.example.com/show/rss/",
            "http://feeds.example.com/show/rss",
            "http://feeds.example.com:80/show/rss",
            "  https://feeds.example.com/show/rss#latest  ",
        ] {
            assert!(base.equivalent(&address(variant)), "{variant}");
        }
    }

    #[test]
    fn different_feeds_are_not_equivalent() {
        let base = address("https://feeds.example.com/show/rss");
        for other in [
            "https://feeds.example.com/show/RSS",
            "https://feeds.example.com/show/rss?page=2",
            "https://listener:secret@feeds.example.com/show/rss",
            "https://feeds.example.com:8443/show/rss",
            "https://www.feeds.example.com/show/rss",
            "https://feeds.example.org/show/rss",
        ] {
            assert!(!base.equivalent(&address(other)), "{other}");
        }
    }
}

mod private {
    use super::address;

    #[test]
    fn credential_bearing_addresses_are_private() {
        let mut private = vec![
            "https://listener:secret@feeds.example.com/rss".to_string(),
            "https://listener@feeds.example.com/rss".to_string(),
            "https://feeds.example.com/rss?id=Ab12Cd34Ef56Gh78".to_string(),
            "https://feeds.example.com/AbCd1234EfGh5678/rss".to_string(),
            "https://feeds.example.com/feeds/a1b2c3d4e5f6a7b8c9d0".to_string(),
            "https://feeds.example.com/rss?TOKEN=x".to_string(),
        ];
        for name in [
            "token",
            "key",
            "apikey",
            "api_key",
            "auth",
            "access_token",
            "secret",
            "password",
            "pass",
            "sig",
            "signature",
            "session",
            "uid",
            "subscriber",
            "private",
        ] {
            private.push(format!("https://feeds.example.com/rss?format=xml&{name}=1"));
        }
        for input in &private {
            assert!(address(input).is_private(), "{input}");
        }
    }

    #[test]
    fn ordinary_addresses_are_public() {
        for input in [
            "https://feeds.example.com/podcast/feed.xml",
            "https://feeds.example.com/rss",
            "https://feeds.example.com/ADV1234567890",
            "https://anchor.example.net/s/1234abcd/podcast/rss",
            "https://feeds.example.com/abc123def456ghi",
            "https://feeds.example.com/averyveryverylongshowname/rss",
            "https://feeds.example.com/rss?format=xml&page=2",
            "https://feeds.example.com/rss?id=1234567890123456789",
            "http://feeds.example.org/show/episodes.rss",
        ] {
            assert!(!address(input).is_private(), "{input}");
        }
    }
}

mod redaction {
    use kora_feed::address::{AddressError, FeedAddress};

    use super::{address, common};

    #[test]
    fn debug_output_shows_only_host_and_privacy() {
        let inputs = [
            "https://listener:secret@private.example.com/AbCd1234EfGh5678/rss?token=abc",
            "https://public.example.org/show/feed.xml?format=xml",
        ];
        for input in inputs {
            let rendered = format!("{:?}", address(input));
            common::assert_no_address(&rendered, &inputs);
        }
        assert_eq!(
            format!("{:?}", address(inputs[0])),
            r#"FeedAddress { host: "private.example.com", private: true, .. }"#
        );
    }

    #[test]
    fn errors_reveal_no_part_of_the_input() {
        let rejected = [
            "",
            "feeds.example.com/AbCd1234EfGh5678/rss",
            "http://:8080/AbCd1234EfGh5678/rss",
            "file:///Users/listener/AbCd1234EfGh5678.xml",
            "javascript:alert('AbCd1234EfGh5678')",
        ];
        for input in rejected {
            let error: AddressError = FeedAddress::parse(input).unwrap_err();
            let rendered = format!("{error:?} {error}");
            common::assert_no_address(&rendered, &rejected[1..]);
            assert!(!rendered.contains("AbCd1234EfGh5678"), "{rendered}");
        }
    }
}

mod canonical {
    use kora_feed::address::{AddressError, FeedAddress};

    use super::address;

    #[test]
    fn entered_addresses_become_one_canonical_form() {
        for (input, expected) in [
            (
                "  https://feeds.example.com/show.xml \n",
                "https://feeds.example.com/show.xml",
            ),
            (
                "feed:https://feeds.example.com/show.xml",
                "https://feeds.example.com/show.xml",
            ),
            (
                "FEED:http://feeds.example.com/show.xml",
                "http://feeds.example.com/show.xml",
            ),
            (
                "feed://feeds.example.com/show.xml",
                "http://feeds.example.com/show.xml",
            ),
            (
                "itpc://feeds.example.com/show.xml",
                "http://feeds.example.com/show.xml",
            ),
            (
                "pcast://feeds.example.com/show.xml",
                "http://feeds.example.com/show.xml",
            ),
            (
                "podcast://feeds.example.com/show.xml",
                "http://feeds.example.com/show.xml",
            ),
            (
                "https://FEEDS.Example.COM/Show.xml",
                "https://feeds.example.com/Show.xml",
            ),
            (
                "https://feeds.example.com:443/show.xml",
                "https://feeds.example.com/show.xml",
            ),
            (
                "http://feeds.example.com:80/show.xml",
                "http://feeds.example.com/show.xml",
            ),
            (
                "https://feeds.example.com/show.xml#latest",
                "https://feeds.example.com/show.xml",
            ),
            ("https://feeds.example.com", "https://feeds.example.com/"),
            (
                "https://feeds.example.com:8443/show.xml?format=rss",
                "https://feeds.example.com:8443/show.xml?format=rss",
            ),
        ] {
            assert_eq!(address(input).expose_canonical(), expected, "{input:?}");
        }
    }

    #[test]
    fn unusable_addresses_are_rejected_with_a_reason() {
        for (input, expected) in [
            ("", AddressError::Empty),
            ("   ", AddressError::Empty),
            ("feeds.example.com/show.xml", AddressError::Malformed),
            ("/show.xml", AddressError::Malformed),
            ("http://", AddressError::MissingHost),
            ("https://:8080/show.xml", AddressError::MissingHost),
            (
                "file:///Users/listener/show.xml",
                AddressError::UnsupportedScheme,
            ),
            ("data:text/plain,hello", AddressError::UnsupportedScheme),
            ("javascript:alert(1)", AddressError::UnsupportedScheme),
            (
                "ftp://feeds.example.com/show.xml",
                AddressError::UnsupportedScheme,
            ),
        ] {
            assert_eq!(FeedAddress::parse(input), Err(expected), "{input:?}");
        }
    }
}

mod secured {
    use super::address;

    #[test]
    fn secured_addresses() {
        for (input, expected) in [
            (
                "http://feeds.example.com/show.xml",
                "https://feeds.example.com/show.xml",
            ),
            (
                "http://feeds.example.com:80/show.xml",
                "https://feeds.example.com/show.xml",
            ),
            (
                "feed://feeds.example.com/show.xml",
                "https://feeds.example.com/show.xml",
            ),
            (
                "itpc://feeds.example.com/show.xml?format=rss",
                "https://feeds.example.com/show.xml?format=rss",
            ),
            (
                "pcast://feeds.example.com/show.xml",
                "https://feeds.example.com/show.xml",
            ),
            (
                "feed:http://feeds.example.com/show.xml",
                "https://feeds.example.com/show.xml",
            ),
            (
                "http://listener:secret@feeds.example.com:8080/rss",
                "https://listener:secret@feeds.example.com:8080/rss",
            ),
            (
                "https://feeds.example.com/show.xml",
                "https://feeds.example.com/show.xml",
            ),
        ] {
            let original = address(input);
            let secured = original.secured();
            assert_eq!(secured.expose_canonical(), expected, "{input:?}");
            assert!(secured.equivalent(&original), "{input:?}");
            assert_eq!(secured.equivalence_key(), original.equivalence_key());
            assert_eq!(secured.is_private(), original.is_private(), "{input:?}");
            assert_eq!(secured.secured(), secured, "{input:?}");
        }
    }
}
