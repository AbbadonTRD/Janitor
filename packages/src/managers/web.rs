//! Asks the registries themselves: what there is, and what the newest version of something is.

use super::Manager;
use crate::version;
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::sync::LazyLock;

/// One package in a registry. Nobody checks what people put in there, so it also says who did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    pub name: String,
    pub version: String,
    pub text: String,
    pub maker: Option<String>,
    /// How often it was fetched, over the time that this registry counts.
    pub loads: Option<u64>,
    pub page: String,
}

/// The registry that a manager gets its packages from.
fn registry(manager: Manager) -> Option<Manager> {
    Some(match manager {
        Manager::Npm | Manager::Pnpm | Manager::Bun => Manager::Npm,
        Manager::Pip | Manager::Uv => Manager::Pip,
        Manager::Ps5 | Manager::Ps7 => Manager::Ps7,
        Manager::Dotnet | Manager::Cargo | Manager::Choco => manager,
        _ => return None,
    })
}

/// Where to search. Nothing for managers without a registry that can be asked, and for words that cannot be a name
/// where only whole names can be asked for.
pub fn address(manager: Manager, query: &str) -> Option<String> {
    let query = query.trim();
    if query.is_empty() || query.len() > 200 {
        return None;
    }
    let q = encoded(query);
    // A text stands between two of these there, and one inside is written twice.
    let quoted = encoded(&query.replace('\'', "''"));
    Some(match registry(manager)? {
        Manager::Npm => format!("https://registry.npmjs.org/-/v1/search?text={q}&size=20"),
        // It has no search for programs, only an answer for each name.
        Manager::Pip => format!("https://pypi.org/pypi/{}/json", manager.allows(query).then_some(q)?),
        Manager::Dotnet => format!("https://azuresearch-usnc.nuget.org/query?q={q}&packageType=DotnetTool&semVerLevel=2.0.0&take=20"),
        Manager::Cargo => format!("https://crates.io/api/v1/crates?q={q}&per_page=20"),
        Manager::Choco => format!("https://community.chocolatey.org/api/v2/{}", feed(&quoted)),
        _ => format!("https://www.powershellgallery.com/api/v2/{}", feed(&quoted)),
    })
}

fn feed(query: &str) -> String {
    format!("Search()?searchTerm=%27{query}%27&%24filter=IsLatestVersion&%24top=20&includePrerelease=false&targetFramework=%27%27")
}

/// For managers that cannot say themselves what is newer.
pub fn newest_address(manager: Manager, name: &str) -> Option<String> {
    if !manager.allows(name) {
        return None;
    }
    Some(match manager {
        Manager::Dotnet => format!("https://azuresearch-usnc.nuget.org/query?q=packageid:{}&packageType=DotnetTool&semVerLevel=2.0.0&take=1", encoded(name)),
        Manager::Cargo => format!("https://index.crates.io/{}", index_path(&name.to_lowercase())),
        Manager::Ps5 | Manager::Ps7 => {
            format!("https://www.powershellgallery.com/api/v2/Packages?%24filter=Id%20eq%20%27{}%27%20and%20IsLatestVersion", encoded(name))
        }
        Manager::Uv | Manager::Pip => format!("https://pypi.org/pypi/{}/json", encoded(name)),
        _ => return None,
    })
}

/// Only answers if the registry has or had exactly this version. A package of the same name from elsewhere has others.
pub fn version_address(manager: Manager, name: &str, version: &str) -> Option<String> {
    let (name, version) = (encoded(manager.allows(name).then_some(name)?), encoded(version));
    Some(match manager {
        Manager::Dotnet => {
            let (name, version) = (name.to_lowercase(), version.to_lowercase());
            format!("https://api.nuget.org/v3-flatcontainer/{name}/{version}/{name}.nuspec")
        }
        Manager::Choco => format!("https://community.chocolatey.org/api/v2/Packages(Id='{name}',Version='{version}')"),
        _ => return None,
    })
}

/// Whether there is a program in it at all. Most of what is there are parts for other programs.
pub fn program_address(manager: Manager, name: &str, version: &str) -> Option<String> {
    (manager == Manager::Cargo && manager.allows(name)).then(|| format!("https://crates.io/api/v1/crates/{}/{}", encoded(name), encoded(version)))
}

/// Nothing if the answer does not say it.
pub fn has_program(body: &[u8]) -> Option<bool> {
    let all: Value = serde_json::from_slice(body).ok()?;
    Some(!all.pointer("/version/bin_names")?.as_array()?.is_empty())
}

/// The index has folders after the first letters, so that none gets too large.
fn index_path(name: &str) -> String {
    match name.len() {
        1 | 2 => format!("{}/{name}", name.len()),
        3 => format!("3/{}/{name}", &name[..1]),
        _ => format!("{}/{}/{name}", &name[..2], &name[2..4]),
    }
}

/// Nothing if the answer makes no sense. What this manager could not install is left out.
pub fn hits(manager: Manager, body: &[u8]) -> Option<Vec<Hit>> {
    let json = || serde_json::from_slice::<Value>(body).ok();
    let text = |v: &Value, at: &str| v.pointer(at).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    let number = |v: &Value, at: &str| v.pointer(at).and_then(Value::as_u64);
    let list = |all: Value, at: &str| all.pointer(at).and_then(Value::as_array).cloned();
    let mut all: Vec<Hit> = match registry(manager)? {
        Manager::Npm => {
            let one = |o: &Value| {
                let name = text(o, "/package/name")?;
                Some(Hit {
                    version: text(o, "/package/version")?,
                    text: text(o, "/package/description").unwrap_or_default(),
                    maker: text(o, "/package/publisher/username"),
                    loads: number(o, "/downloads/monthly"),
                    page: format!("https://www.npmjs.com/package/{name}"),
                    name,
                })
            };
            list(json()?, "/objects")?.iter().filter_map(one).collect()
        }
        Manager::Pip => {
            let o = json()?;
            let name = text(&o, "/info/name")?;
            vec![Hit {
                version: text(&o, "/info/version")?,
                text: text(&o, "/info/summary").unwrap_or_default(),
                maker: text(&o, "/info/author"),
                loads: None,
                page: format!("https://pypi.org/project/{name}/"),
                name,
            }]
        }
        Manager::Dotnet => {
            let one = |o: &Value| {
                let name = text(o, "/id")?;
                Some(Hit {
                    version: text(o, "/version")?,
                    text: text(o, "/description").unwrap_or_default(),
                    maker: text(o, "/authors/0").or_else(|| text(o, "/authors")),
                    loads: number(o, "/totalDownloads"),
                    page: format!("https://www.nuget.org/packages/{name}"),
                    name,
                })
            };
            list(json()?, "/data")?.iter().filter_map(one).collect()
        }
        Manager::Cargo => {
            let one = |o: &Value| {
                let name = text(o, "/name")?;
                // Without a finished one the program would not be found without its number.
                Some(Hit {
                    version: text(o, "/max_stable_version")?,
                    text: text(o, "/description").unwrap_or_default(),
                    maker: None,
                    loads: number(o, "/downloads"),
                    page: format!("https://crates.io/crates/{name}"),
                    name,
                })
            };
            list(json()?, "/crates")?.iter().filter_map(one).collect()
        }
        from => {
            let one = |e: &Entry| {
                let name = e.get("d:Id").or_else(|| e.get("title"))?;
                Some(Hit {
                    version: e.get("d:NormalizedVersion").or_else(|| e.get("d:Version"))?,
                    text: e.get("summary").or_else(|| e.get("d:Summary")).or_else(|| e.get("d:Description")).unwrap_or_default(),
                    maker: e.get("d:Authors").or_else(|| e.get("name")),
                    loads: e.get("d:DownloadCount").and_then(|n| n.parse().ok()),
                    page: match from {
                        Manager::Choco => format!("https://community.chocolatey.org/packages/{name}"),
                        _ => format!("https://www.powershellgallery.com/packages/{name}"),
                    },
                    name,
                })
            };
            entries(body)?.iter().filter_map(one).collect()
        }
    };
    all.retain(|h| manager.allows(&h.name));
    for hit in &mut all {
        hit.text = one_line(&hit.text);
    }
    Some(all)
}

pub fn newest(manager: Manager, name: &str, body: &[u8]) -> Option<String> {
    match manager {
        // One line for each version there ever was. Those that were taken back are still in it.
        Manager::Cargo => {
            let all = std::str::from_utf8(body).ok()?.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
            let good = all.filter(|v| v["yanked"] == Value::Bool(false)).filter_map(|v| Some(v["vers"].as_str()?.to_string()));
            good.filter(|v| version::is_finished(v)).max_by(|a, b| version::order(a, b).unwrap_or(std::cmp::Ordering::Equal))
        }
        // An answer about another package says nothing about this one.
        _ => hits(manager, body)?.into_iter().find(|h| h.name.eq_ignore_ascii_case(name) || pip_name(&h.name) == pip_name(name)).map(|h| h.version),
    }
}

/// To pip `Foo_Bar`, `foo.bar` and `foo-bar` are the same.
pub fn pip_name(name: &str) -> String {
    let words: Vec<_> = name.split(['-', '_', '.']).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    words.join("-")
}

fn encoded(text: &str) -> String {
    let keep = |b: &u8| b.is_ascii_alphanumeric() || b"-_.~".contains(b);
    text.bytes().map(|b| if keep(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Descriptions have lines, tables and titles in them. One line says enough.
fn one_line(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match words.char_indices().nth(400) {
        Some((at, _)) => format!("{}…", words[..at].trim_end()),
        None => words,
    }
}

/// One entry of the older kind of feed that NuGet had, which the PowerShell Gallery and Chocolatey still use.
struct Entry<'a>(&'a str);

fn entries(body: &[u8]) -> Option<Vec<Entry<'_>>> {
    let all = std::str::from_utf8(body).ok()?;
    if !all.contains("<feed") {
        return None;
    }
    Some(all.split("<entry>").skip(1).map(|e| Entry(e.split("</entry>").next().unwrap_or(e))).collect())
}

impl Entry<'_> {
    fn get(&self, tag: &str) -> Option<String> {
        let start = self.0.match_indices(&format!("<{tag}")).map(|(i, m)| &self.0[i + m.len()..]).find(|r| r.starts_with(['>', ' ']))?;
        let (head, rest) = start.split_once('>')?;
        if head.ends_with('/') {
            return None;
        }
        let text = plain(rest.split_once(&format!("</{tag}>"))?.0.trim());
        (!text.is_empty()).then_some(text)
    }
}

fn plain(text: &str) -> String {
    static SIGN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&(#x?[0-9A-Fa-f]{1,6}|[a-z]{2,4});").expect("it is tested"));
    let sign = |all: &regex::Captures| {
        let code = |n: &str, base| u32::from_str_radix(n, base).ok().and_then(char::from_u32);
        let found = match &all[1] {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            n if n.starts_with("#x") => code(&n[2..], 16),
            n if n.starts_with('#') => code(&n[1..], 10),
            _ => None,
        };
        found.map_or_else(|| all[0].to_string(), String::from)
    };
    SIGN.replace_all(text, sign).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Manager::*;

    macro_rules! sample {
        ($name:literal) => {
            include_bytes!(concat!("../../tests/samples/", $name)).as_slice()
        };
    }

    fn first(m: Manager, body: &[u8]) -> Hit {
        hits(m, body).unwrap().remove(0)
    }

    /// All of these are real answers from December 2026, only shorter.
    #[test]
    fn every_registry_is_read() {
        let npm = first(Bun, sample!("npm-search.json"));
        assert_eq!((npm.name.as_str(), npm.version.as_str(), npm.loads, npm.page.as_str()), ("ripgrep", "0.3.1", Some(148_837), "https://www.npmjs.com/package/ripgrep"));
        assert!(npm.maker.is_some() && npm.text.contains("npm package"));
        let pip = first(Uv, sample!("pypi.json"));
        assert_eq!((pip.name.as_str(), pip.version.as_str(), pip.maker.as_deref(), pip.loads), ("cowsay", "6.1", Some("Vaasudevan Srinivasan"), None));
        let nuget = first(Dotnet, sample!("nuget-search.json"));
        assert_eq!((nuget.name.as_str(), nuget.version.as_str(), nuget.maker.as_deref(), nuget.loads), ("dotnetsay", "3.0.3", Some("Richard Lander"), Some(4_296_338)));
        let cargo = first(Cargo, sample!("crates-search.json"));
        assert_eq!((cargo.name.as_str(), cargo.version.as_str(), cargo.text.as_str()), ("hexyl", "0.17.0", "A command-line hex viewer"));
        for m in [Ps5, Ps7] {
            let ps = hits(m, sample!("psgallery-search.xml")).unwrap();
            assert_eq!(ps.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["PSWriteColor", "PSWriteColorEX"]);
            assert_eq!((ps[0].version.as_str(), ps[0].maker.as_deref(), ps[0].loads), ("1.0.7", Some("Przemyslaw Klys"), Some(1_132_669)));
            assert!(ps[0].text.starts_with("Write-Color is a wrapper"));
        }
        // Here the name only stands in the title.
        let choco = first(Choco, sample!("choco-search.xml"));
        assert_eq!((choco.name.as_str(), choco.version.as_str(), choco.maker.as_deref()), ("hexyl", "0.17.0", Some("David Peter")));
        assert!(choco.text.starts_with("hexyl is a simple hex viewer") && choco.loads.is_some());
    }

    #[test]
    fn a_query_is_encoded() {
        for m in [Npm, Pnpm, Bun, Dotnet, Cargo, Choco, Ps5, Ps7] {
            let all = address(m, " a b&c=d#é' ").unwrap();
            assert!(all.contains("a%20b%26c%3Dd%23%C3%A9%27"), "{all}");
            assert!(all.starts_with("https://") && all.is_ascii(), "{all}");
            assert_eq!((address(m, "  "), address(m, &"x".repeat(300))), (None, None));
        }
        assert!(address(Choco, "it's").unwrap().contains("it%27%27s"));
        // There is no search, so only what can be a name leads there.
        assert_eq!(address(Pip, "cowsay").as_deref(), Some("https://pypi.org/pypi/cowsay/json"));
        assert_eq!((address(Pip, "two words"), address(Uv, "../x"), address(Scoop, "jq"), address(Vcpkg, "zlib")), (None, None, None, None));
    }

    #[test]
    fn names_that_could_not_be_installed_are_left_out() {
        let odd = r#"{"objects":[{"package":{"name":"-g","version":"1.0.0"}},{"package":{"name":"a b","version":"1.0.0"}},{"package":{"name":"ok"}},{"package":{"name":"good","version":"1.0.0"}}]}"#;
        assert_eq!(hits(Npm, odd.as_bytes()).unwrap().iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["good"]);
        let half = r#"{"crates":[{"name":"new","max_stable_version":null,"max_version":"0.1.0-alpha"}]}"#;
        assert_eq!(hits(Cargo, half.as_bytes()), Some(vec![]));
        // Nothing found is something else than an answer nobody understands.
        assert_eq!(hits(Npm, br#"{"objects":[]}"#), Some(vec![]));
        for m in [Npm, Pip, Dotnet, Cargo, Choco, Ps7] {
            for bad in [&b"<html>busy</html>"[..], b"", b"{}", b"[]", &[0xFF, 0xFE]] {
                assert_eq!(hits(m, bad), None, "{m:?} {bad:?}");
            }
        }
    }

    #[test]
    fn the_newest_is_a_finished_one() {
        assert_eq!(newest(Cargo, "hexyl", sample!("crates-index.txt")).as_deref(), Some("0.17.0"));
        let index = br#"{"name":"a","vers":"1.9.0","yanked":false}
{"name":"a","vers":"1.10.0","yanked":false}
{"name":"a","vers":"1.11.0","yanked":true}
{"name":"a","vers":"2.0.0-rc.1","yanked":false}
"#;
        assert_eq!(newest(Cargo, "a", index).as_deref(), Some("1.10.0"));
        assert_eq!(newest(Dotnet, "DotnetSay", sample!("nuget-search.json")).as_deref(), Some("3.0.3"));
        assert_eq!(newest(Ps5, "pswritecolor", sample!("psgallery-one.xml")).as_deref(), Some("1.0.7"));
        assert_eq!(newest(Uv, "CowSay", sample!("pypi.json")).as_deref(), Some("6.1"));
        assert_eq!(newest(Uv, "other", sample!("pypi.json")), None);
        for (name, wanted) in [("a", "1/a"), ("ab", "2/ab"), ("abc", "3/a/abc"), ("Hexyl", "he/xy/hexyl")] {
            assert_eq!(newest_address(Cargo, name), Some(format!("https://index.crates.io/{wanted}")));
        }
        assert_eq!(newest_address(Dotnet, "../x"), None);
        assert_eq!(newest_address(Npm, "cowsay"), None);
    }

    #[test]
    fn a_part_for_other_programs_is_no_program() {
        assert_eq!(has_program(br#"{"version":{"bin_names":["hexyl"]}}"#), Some(true));
        assert_eq!(has_program(br#"{"version":{"bin_names":[]}}"#), Some(false));
        assert_eq!(has_program(br#"{"version":{}}"#), None);
        assert_eq!(program_address(Cargo, "hexyl", "0.17.0").as_deref(), Some("https://crates.io/api/v1/crates/hexyl/0.17.0"));
        assert_eq!(program_address(Npm, "hexyl", "0.17.0"), None);
    }

    #[test]
    fn a_text_is_one_line_without_signs() {
        assert_eq!(plain("a &lt;b&gt; &amp;amp; &#39;c&#39; &#x2F; &nbsp; &#xFFFFFF;"), "a <b> &amp; 'c' / &nbsp; &#xFFFFFF;");
        assert_eq!(one_line("  a\r\n\r\n  b\t c "), "a b c");
        assert_eq!(one_line(&"é ".repeat(500)).chars().count(), 400);
        assert_eq!([pip_name("Foo_Bar"), pip_name("foo.-bar"), pip_name("foo")], ["foo-bar", "foo-bar", "foo"]);
    }
}
