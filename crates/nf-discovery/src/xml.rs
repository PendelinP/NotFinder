//! Just enough XML for WS-Discovery's SOAP messages: element contents by
//! local name, ignoring namespace prefixes (they differ between Windows
//! and wsdd). Pure, never panics on malformed input.

/// The text of every element named `local` (any prefix), unescaped and
/// trimmed. An element that contains other elements gives the text
/// before its first child.
pub fn texts(xml: &str, local: &str) -> Vec<String> {
    elements(xml, local)
        .into_iter()
        .map(|inner| {
            let text = inner.split('<').next().unwrap_or("");
            unescape(text.trim())
        })
        .collect()
}

/// The raw inner XML of every element named `local` (any prefix). Nested
/// elements of the same name aren't supported (WS-Discovery has none).
pub fn elements<'a>(xml: &'a str, local: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(open) = rest.find('<') {
        let after = &rest[open + 1..];
        let Some(end) = after.find('>') else {
            break;
        };
        let tag = &after[..end];
        let body = &after[end + 1..];
        rest = body;
        if tag.starts_with(['/', '?', '!']) {
            continue;
        }
        let name = tag
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        if local_name(name) != local {
            continue;
        }
        if tag.ends_with('/') {
            out.push("");
            continue;
        }
        let Some(close) = find_close(body, local) else {
            break;
        };
        out.push(&body[..close]);
        rest = &body[close..];
    }
    out
}

/// Where `</prefix:local>` starts in `body`.
fn find_close(body: &str, local: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(pos) = body[from..].find("</") {
        let start = from + pos;
        let after = &body[start + 2..];
        let name = after.split('>').next().unwrap_or("").trim();
        if local_name(name) == local {
            return Some(start);
        }
        from = start + 2;
    }
    None
}

fn local_name(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// Replace the five predefined entities and numeric character references.
pub fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        let Some(semi) = after.find(';').filter(|&s| s <= 10) else {
            out.push('&');
            rest = &after[1..];
            continue;
        };
        let entity = &after[1..semi];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &after[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// `text` with `&`, `<` and `>` escaped, for building messages.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATCHES: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" xmlns:wsd="http://schemas.xmlsoap.org/ws/2005/04/discovery">
<soap:Header><wsa:Action>http://schemas.xmlsoap.org/ws/2005/04/discovery/ProbeMatches</wsa:Action></soap:Header>
<soap:Body><wsd:ProbeMatches>
<wsd:ProbeMatch><wsa:EndpointReference><wsa:Address>urn:uuid:1</wsa:Address></wsa:EndpointReference>
<wsd:Types>wsdp:Device pub:Computer</wsd:Types><wsd:XAddrs>http://10.0.0.2:5357/1</wsd:XAddrs></wsd:ProbeMatch>
<d:ProbeMatch><a:EndpointReference><a:Address>urn:uuid:2</a:Address></a:EndpointReference>
<d:Types>wsdp:Device wprt:PrintDeviceType</d:Types><d:XAddrs/></d:ProbeMatch>
</wsd:ProbeMatches></soap:Body></soap:Envelope>"#;

    #[test]
    fn finds_elements_whatever_their_prefix() {
        assert_eq!(
            texts(MATCHES, "Action"),
            ["http://schemas.xmlsoap.org/ws/2005/04/discovery/ProbeMatches"]
        );
        let matches = elements(MATCHES, "ProbeMatch");
        assert_eq!(matches.len(), 2);
        assert_eq!(texts(matches[0], "Address"), ["urn:uuid:1"]);
        assert_eq!(texts(matches[0], "Types"), ["wsdp:Device pub:Computer"]);
        assert_eq!(texts(matches[1], "Address"), ["urn:uuid:2"]);
        assert_eq!(texts(matches[1], "XAddrs"), [""]);
        // The outer element's own text stops at its first child.
        assert_eq!(texts(MATCHES, "ProbeMatches"), [""]);
    }

    #[test]
    fn unescapes_entities() {
        assert_eq!(
            unescape("A&amp;B &lt;x&gt; &#65;&#x42; &bogus; &"),
            "A&B <x> AB &bogus; &"
        );
        assert_eq!(escape("a&b<c>"), "a&amp;b&lt;c&gt;");
    }

    #[test]
    fn malformed_input_gives_what_it_can() {
        assert!(texts("<a:Address>x", "Address").is_empty());
        assert!(texts("<<<>>>", "Address").is_empty());
        assert!(texts("", "Address").is_empty());
        assert_eq!(texts("<Address>é</Address>", "Address"), ["é"]);
    }
}
