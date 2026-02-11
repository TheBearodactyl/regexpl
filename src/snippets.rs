#[derive(Clone)]
pub struct Snippet {
    pub name: &'static str,
    pub pattern: &'static str,
    pub description: &'static str,
    pub sample: &'static str,
}

pub struct SnippetCategory {
    pub name: &'static str,
    pub items: &'static [Snippet],
}

pub static SNIPPET_CATEGORIES: &[SnippetCategory] = &[
    SnippetCategory {
        name: "Validation",
        items: &[
            Snippet {
                name: "Email",
                pattern: r"[\w.+-]+@[\w-]+\.[\w.]+",
                description: "Match email addresses",
                sample: "user@example.com",
            },
            Snippet {
                name: "URL",
                pattern: r"https?://[^\s/$.?#].[^\s]*",
                description: "Match HTTP/HTTPS URLs",
                sample: "https://example.com/path?q=1",
            },
            Snippet {
                name: "IPv4",
                pattern: r"\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\b",
                description: "Match IPv4 addresses",
                sample: "192.168.1.1",
            },
            Snippet {
                name: "UUID",
                pattern: r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}",
                description: "Match UUIDs",
                sample: "550e8400-e29b-41d4-a716-446655440000",
            },
            Snippet {
                name: "Hex Color",
                pattern: r"#(?:[0-9a-fA-F]{3}){1,2}\b",
                description: "Match hex color codes (#RGB or #RRGGBB)",
                sample: "#ff9900 #abc",
            },
        ],
    },
    SnippetCategory {
        name: "Date & Time",
        items: &[
            Snippet {
                name: "ISO Date",
                pattern: r"\d{4}-\d{2}-\d{2}",
                description: "Match YYYY-MM-DD dates",
                sample: "2025-02-10",
            },
            Snippet {
                name: "US Date",
                pattern: r"\d{2}/\d{2}/\d{4}",
                description: "Match MM/DD/YYYY dates",
                sample: "02/10/2025",
            },
            Snippet {
                name: "Time",
                pattern: r"\d{1,2}:\d{2}(?::\d{2})?",
                description: "Match HH:MM or HH:MM:SS times",
                sample: "14:30:00",
            },
            Snippet {
                name: "ISO Datetime",
                pattern: r"\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}",
                description: "Match ISO 8601 datetimes",
                sample: "2025-02-10T14:30:00",
            },
        ],
    },
    SnippetCategory {
        name: "Numbers",
        items: &[
            Snippet {
                name: "Integer",
                pattern: r"-?\d+",
                description: "Match positive or negative integers",
                sample: "42 -7 0",
            },
            Snippet {
                name: "Decimal",
                pattern: r"-?\d+\.\d+",
                description: "Match decimal numbers",
                sample: "3.14 -0.5",
            },
            Snippet {
                name: "Thousands",
                pattern: r"\d{1,3}(?:,\d{3})*(?:\.\d+)?",
                description: "Match comma-separated numbers",
                sample: "1,234,567.89",
            },
            Snippet {
                name: "Hex Number",
                pattern: r"0x[0-9a-fA-F]+",
                description: "Match hexadecimal numbers",
                sample: "0xFF 0x1a2B",
            },
        ],
    },
    SnippetCategory {
        name: "Text Processing",
        items: &[
            Snippet {
                name: "Quoted String",
                pattern: r#""[^"]*"|'[^']*'"#,
                description: "Match single or double quoted strings",
                sample: r#""hello" 'world'"#,
            },
            Snippet {
                name: "Duplicate Words",
                pattern: r"\b(\w+)\s+\1\b",
                description: "Find repeated consecutive words",
                sample: "the the quick brown fox fox",
            },
            Snippet {
                name: "Trim Whitespace",
                pattern: r"^\s+|\s+$",
                description: "Match leading/trailing whitespace",
                sample: "  hello world  ",
            },
            Snippet {
                name: "Non-empty Line",
                pattern: r"(?m)^.+$",
                description: "Match non-empty lines (multiline)",
                sample: "line1\n\nline3",
            },
            Snippet {
                name: "HTML Tag",
                pattern: r"<[^>]+>",
                description: "Match HTML/XML tags",
                sample: "<div class=\"x\">text</div>",
            },
            Snippet {
                name: "Word Boundary",
                pattern: r"\b\w+\b",
                description: "Match whole words",
                sample: "hello world foo",
            },
        ],
    },
    SnippetCategory {
        name: "Identifiers",
        items: &[
            Snippet {
                name: "US Phone",
                pattern: r"(?:\+?1[-.\s]?)?\(?\d{3}\)?[-.\s]?\d{3}[-.\s]?\d{4}",
                description: "Match US phone numbers",
                sample: "(555) 123-4567",
            },
            Snippet {
                name: "US Zip Code",
                pattern: r"\b\d{5}(?:-\d{4})?\b",
                description: "Match US ZIP codes (5 or 9 digit)",
                sample: "90210 10001-1234",
            },
            Snippet {
                name: "Semver",
                pattern: r"\d+\.\d+\.\d+(?:-[\w.]+)?(?:\+[\w.]+)?",
                description: "Match semantic version strings",
                sample: "1.2.3-beta.1+build.42",
            },
            Snippet {
                name: "MAC Address",
                pattern: r"(?:[0-9a-fA-F]{2}:){5}[0-9a-fA-F]{2}",
                description: "Match MAC addresses",
                sample: "00:1A:2B:3C:4D:5E",
            },
        ],
    },
];

#[derive(Clone)]
pub enum SnippetEntry {
    Category(&'static str),
    Item(Snippet),
}

pub fn get_flattened_snippets() -> Vec<SnippetEntry> {
    let mut entries = Vec::new();
    for category in SNIPPET_CATEGORIES {
        entries.push(SnippetEntry::Category(category.name));
        for item in category.items {
            entries.push(SnippetEntry::Item(item.clone()));
        }
    }
    entries
}
