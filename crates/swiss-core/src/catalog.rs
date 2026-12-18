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

    pub fn tools(self) -> impl Iterator<Item = &'static Tool> {
        TOOLS.iter().filter(move |t| t.group == self)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Tool {
    /// Stable identifier, also used as the headless scene and element name.
    pub id: &'static str,
    pub name: &'static str,
    pub group: Group,
    pub summary: &'static str,
}

const fn tool(id: &'static str, name: &'static str, group: Group, summary: &'static str) -> Tool {
    Tool {
        id,
        name,
        group,
        summary,
    }
}

pub static TOOLS: [Tool; 16] = [
    tool(
        "base64",
        "Base64",
        Group::EncodeDecode,
        "Encode and decode text and files",
    ),
    tool(
        "url",
        "URL",
        Group::EncodeDecode,
        "Encode, decode and take apart URLs",
    ),
    tool(
        "html",
        "HTML entities",
        Group::EncodeDecode,
        "Encode and decode HTML entities",
    ),
    tool(
        "jwt",
        "JWT",
        Group::Security,
        "Decode tokens and verify signatures",
    ),
    tool(
        "certificate",
        "Certificate viewer",
        Group::Security,
        "Read PEM, DER and PFX certificates",
    ),
    tool(
        "keys",
        "Key generator",
        Group::Security,
        "Create key pairs and random secrets",
    ),
    tool("hash", "Hash", Group::Security, "Hash text and files"),
    tool(
        "password",
        "Password generator",
        Group::Security,
        "Create strong passwords",
    ),
    tool(
        "qr",
        "QR code",
        Group::QrCodes,
        "Generate and read QR codes",
    ),
    tool(
        "json",
        "JSON formatter",
        Group::DataConversion,
        "Format, minify and validate JSON",
    ),
    tool(
        "json-yaml",
        "JSON ↔ YAML",
        Group::DataConversion,
        "Convert between JSON and YAML",
    ),
    tool(
        "timestamp",
        "Date and timestamp",
        Group::DataConversion,
        "Convert between Unix time and dates",
    ),
    tool(
        "number-base",
        "Number base",
        Group::DataConversion,
        "Convert between number bases",
    ),
    tool(
        "uuid",
        "UUID",
        Group::DataConversion,
        "Create and inspect UUIDs and ULIDs",
    ),
    tool(
        "regex",
        "Regex tester",
        Group::Text,
        "Test regular expressions",
    ),
    tool(
        "compare",
        "Text compare",
        Group::Text,
        "Show the differences between two texts",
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
    fn find_returns_the_matching_tool() {
        assert_eq!(find("jwt").map(|t| t.name), Some("JWT"));
        assert_eq!(find("missing"), None);
    }
}
