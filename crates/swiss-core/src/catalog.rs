//! The list of tools in the app, in sidebar order.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    EncodeDecode,
    Security,
    QrCodes,
    DataConversion,
    Text,
}

impl Group {
    pub const ALL: [Group; 5] = [
        Group::EncodeDecode,
        Group::Security,
        Group::QrCodes,
        Group::DataConversion,
        Group::Text,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::EncodeDecode => "Encode and decode",
            Group::Security => "Security",
            Group::QrCodes => "QR codes",
            Group::DataConversion => "Data and conversion",
            Group::Text => "Text",
        }
    }

    /// Stable identifier, used in saved settings and element keys.
    pub fn id(self) -> &'static str {
        match self {
            Group::EncodeDecode => "encode-decode",
            Group::Security => "security",
            Group::QrCodes => "qr-codes",
            Group::DataConversion => "data-conversion",
            Group::Text => "text",
        }
    }

    pub fn from_id(id: &str) -> Option<Group> {
        Group::ALL.into_iter().find(|g| g.id() == id)
    }

    pub fn tools(self) -> impl Iterator<Item = &'static Tool> {
        TOOLS.iter().filter(move |t| t.group == self)
    }
}

#[derive(Debug)]
pub struct Tool {
    /// Stable identifier, also used as the headless scene and element name.
    pub id: &'static str,
    pub name: &'static str,
    pub group: Group,
    pub summary: &'static str,
    /// Other words people search with, in lower case.
    pub search_terms: &'static [&'static str],
    /// Recognises pasted content this tool can use, for smart paste.
    pub detect: Option<crate::paste::Detect>,
}

/// Tools are the same when their IDs are.
impl PartialEq for Tool {
    fn eq(&self, other: &Tool) -> bool {
        self.id == other.id
    }
}

impl Eq for Tool {}

impl Tool {
    const fn detect(mut self, detect: crate::paste::Detect) -> Tool {
        self.detect = Some(detect);
        self
    }
}

const fn tool(
    id: &'static str,
    name: &'static str,
    group: Group,
    summary: &'static str,
    search_terms: &'static [&'static str],
) -> Tool {
    Tool {
        id,
        name,
        group,
        summary,
        search_terms,
        detect: None,
    }
}

pub static TOOLS: [Tool; 20] = [
    tool(
        "base64",
        "Base64",
        Group::EncodeDecode,
        "Encode and decode text and files",
        &["b64", "base 64", "encode", "decode", "data uri"],
    )
    .detect(crate::paste::detect_base64),
    tool(
        "url",
        "URL",
        Group::EncodeDecode,
        "Encode, decode and take apart URLs",
        &["percent", "encode", "decode", "query", "uri"],
    )
    .detect(crate::paste::detect_url),
    tool(
        "html",
        "HTML entities",
        Group::EncodeDecode,
        "Encode and decode HTML entities",
        &["entities", "escape", "unescape", "amp"],
    )
    .detect(crate::paste::detect_html),
    tool(
        "escape",
        "String escape",
        Group::EncodeDecode,
        "Escape and unescape strings for code",
        &[
            "unescape",
            "quote",
            "backslash",
            "string literal",
            "stringify",
        ],
    )
    .detect(crate::paste::detect_escape),
    tool(
        "jwt",
        "JWT",
        Group::Security,
        "Decode tokens and verify signatures",
        &["token", "bearer", "jws", "claims", "signature"],
    )
    .detect(crate::paste::detect_jwt),
    tool(
        "certificate",
        "Certificate viewer",
        Group::Security,
        "Read PEM, DER and PFX certificates",
        &[
            "x509", "x.509", "pem", "der", "pfx", "p12", "ssl", "tls", "cert",
        ],
    )
    .detect(crate::paste::detect_certificate),
    tool(
        "keys",
        "Key generator",
        Group::Security,
        "Create key pairs and random secrets",
        &["rsa", "ecdsa", "ed25519", "ssh", "keypair", "secret"],
    ),
    tool(
        "hash",
        "Hash",
        Group::Security,
        "Hash text and files",
        &[
            "md5", "sha1", "sha256", "sha3", "hmac", "checksum", "digest",
        ],
    )
    .detect(crate::paste::detect_hash),
    tool(
        "password",
        "Password generator",
        Group::Security,
        "Create strong passwords",
        &["passphrase", "random", "generator"],
    ),
    tool(
        "qr",
        "QR code",
        Group::QrCodes,
        "Generate and read QR codes",
        &["qr code", "barcode", "scan"],
    )
    .detect(crate::paste::detect_qr),
    tool(
        "json",
        "JSON formatter",
        Group::DataConversion,
        "Format, minify and validate JSON",
        &["format", "pretty", "minify", "validate", "beautify"],
    )
    .detect(crate::paste::detect_json),
    tool(
        "json-yaml",
        "JSON ↔ YAML",
        Group::DataConversion,
        "Convert between JSON and YAML",
        &["yaml", "yml", "convert"],
    )
    .detect(crate::paste::detect_json_yaml),
    tool(
        "csv-json",
        "CSV ↔ JSON",
        Group::DataConversion,
        "Convert between CSV and JSON",
        &["csv", "table", "spreadsheet", "excel", "tsv", "convert"],
    )
    .detect(crate::paste::detect_csv),
    tool(
        "xml",
        "XML formatter",
        Group::DataConversion,
        "Format, minify and check XML",
        &["format", "pretty", "minify", "validate", "beautify", "soap"],
    )
    .detect(crate::paste::detect_xml),
    tool(
        "sql",
        "SQL formatter",
        Group::DataConversion,
        "Format and minify SQL",
        &[
            "format",
            "pretty",
            "query",
            "beautify",
            "sp_executesql",
            "minify",
        ],
    )
    .detect(crate::paste::detect_sql),
    tool(
        "timestamp",
        "Date and timestamp",
        Group::DataConversion,
        "Convert between Unix time and dates",
        &["unix", "epoch", "time", "date", "iso 8601"],
    )
    .detect(crate::paste::detect_timestamp),
    tool(
        "number-base",
        "Number base",
        Group::DataConversion,
        "Convert between number bases",
        &["binary", "hex", "hexadecimal", "octal", "decimal", "radix"],
    )
    .detect(crate::paste::detect_number_base),
    tool(
        "uuid",
        "UUID",
        Group::DataConversion,
        "Create and inspect UUIDs and ULIDs",
        &["guid", "ulid", "id", "v4", "v7"],
    )
    .detect(crate::paste::detect_uuid),
    tool(
        "regex",
        "Regex tester",
        Group::Text,
        "Test regular expressions",
        &["regular expression", "regexp", "pattern", "match"],
    ),
    tool(
        "compare",
        "Text compare",
        Group::Text,
        "Show the differences between two texts",
        &["diff", "difference", "text diff"],
    ),
];

pub fn find(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique() {
        let ids: HashSet<_> = TOOLS.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), TOOLS.len());
    }

    #[test]
    fn groups_list_every_tool_once_in_catalog_order() {
        let grouped: Vec<_> = Group::ALL
            .iter()
            .flat_map(|g| g.tools())
            .map(|t| t.id)
            .collect();
        let all: Vec<_> = TOOLS.iter().map(|t| t.id).collect();
        assert_eq!(grouped, all);
    }

    #[test]
    fn every_tool_has_lower_case_search_terms() {
        for tool in &TOOLS {
            assert!(
                !tool.search_terms.is_empty(),
                "{} has no search terms",
                tool.id
            );
            for term in tool.search_terms {
                assert_eq!(*term, term.to_lowercase(), "{} term {term}", tool.id);
            }
        }
    }

    #[test]
    fn group_ids_round_trip() {
        for group in Group::ALL {
            assert_eq!(Group::from_id(group.id()), Some(group));
        }
        assert_eq!(Group::from_id("nope"), None);
    }

    #[test]
    fn find_returns_the_matching_tool() {
        assert_eq!(find("jwt").map(|t| t.name), Some("JWT"));
        assert_eq!(find("missing"), None);
    }
}
