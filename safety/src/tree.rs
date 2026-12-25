//! Reads, writes, compares and deletes a registry key with everything below it, byte for byte.

use janitor_core::registry::Branch;
use serde::{Deserialize, Serialize};
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the key does not exist")]
    Missing,
    #[error("the key exists already")]
    Exists,
    #[error("the key changed")]
    Changed,
    #[error("the key is a link")]
    Link,
    #[error("not a usable key path")]
    Path,
    /// A name that is not valid text could not be put back exactly.
    #[error("a name cannot be saved")]
    Name,
    #[error("Windows: {0}")]
    Windows(#[from] windows::core::Error),
}

/// Sorted by path, so a key always comes before the keys in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tree {
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    /// Below the key itself, which is the empty path.
    pub path: String,
    /// Sorted by name. The default value has no name.
    pub values: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Value {
    pub name: String,
    pub kind: u32,
    #[serde(with = "hex")]
    pub data: Vec<u8>,
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: we own the handle.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Everything below a key. Read twice, because a change in between would silently lose something.
pub fn read(branch: &Branch) -> Result<Tree, Error> {
    let mut last = read_once(branch)?;
    for _ in 0..3 {
        let next = read_once(branch)?;
        if next == last {
            return Ok(next);
        }
        last = next;
    }
    Err(Error::Changed)
}

fn read_once(branch: &Branch) -> Result<Tree, Error> {
    let top = open(branch, KEY_READ)?;
    let mut nodes = vec![Node { path: String::new(), values: values(&top)? }];
    let mut names: Vec<String> = subkeys(&top)?;
    while let Some(path) = names.pop() {
        let key = open_below(&top, &path, KEY_READ)?;
        names.extend(subkeys(&key)?.into_iter().map(|n| format!(r"{path}\{n}")));
        nodes.push(Node { values: values(&key)?, path });
    }
    nodes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Tree { nodes })
}

/// Names of the keys directly below. Only this also works for a main key.
pub fn children(branch: &Branch) -> Result<Vec<String>, Error> {
    subkeys(&open_along(hive(branch), &names(&branch.path)?, KEY_READ)?)
}

/// The values of a key that are text. Empty if it cannot be read.
pub(crate) fn texts(branch: &Branch) -> Vec<(String, String)> {
    let text = |v: Value| {
        let wide = v.data.as_chunks().0.iter().map(|b| u16::from_le_bytes(*b)).take_while(|&c| c != 0);
        let known = matches!(REG_VALUE_TYPE(v.kind), REG_SZ | REG_EXPAND_SZ);
        known.then(|| (v.name, String::from_utf16_lossy(&wide.collect::<Vec<_>>())))
    };
    open(branch, KEY_READ).and_then(|key| values(&key)).unwrap_or_default().into_iter().filter_map(text).collect()
}

/// The values of a key that are numbers. Empty if it cannot be read.
pub(crate) fn numbers(branch: &Branch) -> Vec<(String, u32)> {
    let number = |v: Value| Some((v.name, u32::from_le_bytes(v.data.try_into().ok()?)));
    open(branch, KEY_READ).and_then(|key| values(&key)).unwrap_or_default().into_iter().filter_map(number).collect()
}

/// One value of a key.
pub(crate) fn value(branch: &Branch, name: &str) -> Result<Value, Error> {
    let all = values(&open(branch, KEY_READ)?)?;
    all.into_iter().find(|v| v.name.eq_ignore_ascii_case(name)).ok_or(Error::Missing)
}

/// Deletes the value only if it still is exactly this one.
pub(crate) fn delete_value(branch: &Branch, expected: &Value) -> Result<(), Error> {
    if value(branch, &expected.name)? != *expected {
        return Err(Error::Changed);
    }
    let key = open(branch, KEY_READ | KEY_WRITE)?;
    // SAFETY: the key is open and the name lives until the call returns.
    unsafe { RegDeleteValueW(key.0, &HSTRING::from(&expected.name)) }.ok()?;
    Ok(())
}

/// Never touches a value that exists.
pub(crate) fn write_value(branch: &Branch, new: &Value) -> Result<(), Error> {
    match value(branch, &new.name) {
        Err(Error::Missing) => {}
        Err(e) => return Err(e),
        Ok(_) => return Err(Error::Exists),
    }
    let key = match open(branch, KEY_READ | KEY_WRITE) {
        Err(Error::Missing) => create(hive(branch), &parts(&branch.path)?.join("\\"))?.ok_or(Error::Exists)?,
        key => key?,
    };
    set(&key, new)?;
    match value(branch, &new.name)? == *new {
        true => Ok(()),
        false => Err(Error::Changed),
    }
}

/// Creates the key. Never touches one that exists. Leaves nothing behind if it fails.
pub fn write(branch: &Branch, tree: &Tree) -> Result<(), Error> {
    let parts = parts(&branch.path)?;
    let paths = tree.nodes.iter().map(|n| n.path.as_str());
    let complete = tree.nodes.first().is_some_and(|n| n.path.is_empty());
    if !complete || !paths.skip(1).all(|p| p.split('\\').all(is_name)) {
        return Err(Error::Path);
    }
    match open(branch, KEY_READ) {
        Err(Error::Missing) => {}
        Err(e) => return Err(e),
        Ok(_) => return Err(Error::Exists),
    }
    let top = create(hive(branch), &parts.join("\\"))?.ok_or(Error::Exists)?;
    let filled = fill(&top, tree).and_then(|()| match read(branch)? == *tree {
        true => Ok(()),
        false => Err(Error::Changed),
    });
    if filled.is_err() {
        if let Ok(own) = read(branch) {
            let _ = delete(branch, &own);
        }
    }
    filled
}

fn fill(top: &Key, tree: &Tree) -> Result<(), Error> {
    for node in &tree.nodes {
        let below = match node.path.as_str() {
            "" => None,
            path => Some(create(top.0, path)?.ok_or(Error::Exists)?),
        };
        let key = below.as_ref().unwrap_or(top);
        node.values.iter().try_for_each(|value| set(key, value))?;
    }
    // SAFETY: the key is open.
    Ok(unsafe { RegFlushKey(top.0) }.ok()?)
}

fn set(key: &Key, value: &Value) -> Result<(), Error> {
    let kind = REG_VALUE_TYPE(value.kind);
    // Windows looks behind a text without an end and adds a zero it finds there.
    let guarded = [&value.data[..], &[0xFF; 2]].concat();
    let data = (!value.data.is_empty()).then_some(&guarded[..value.data.len()]);
    // SAFETY: name and data live until the call returns.
    Ok(unsafe { RegSetValueExW(key.0, &HSTRING::from(&value.name), None, kind, data) }.ok()?)
}

/// Deletes the key only if it still is exactly `expected`. If something gets in the way, puts back what is gone.
pub fn delete(branch: &Branch, expected: &Tree) -> Result<(), Error> {
    let parts = parts(&branch.path)?;
    if read(branch)? != *expected {
        return Err(Error::Changed);
    }
    let top = open(branch, KEY_READ | KEY_WRITE)?;
    let parent = Branch { machine: branch.machine, path: parts[..parts.len() - 1].join("\\") };
    let parent = open_unchecked(hive(&parent), &parent.path, KEY_READ | KEY_WRITE)?;
    let name = parts[parts.len() - 1];
    for (left, node) in expected.nodes.iter().enumerate().rev() {
        let gone = (|| {
            let (from, path) = if left == 0 { (&parent, name) } else { (&top, node.path.as_str()) };
            if values(&open_below(from, path, KEY_READ)?)? != node.values {
                return Err(Error::Changed);
            }
            // Fails if somebody added a key below in the meantime.
            // SAFETY: the handle is open and the name lives until the call returns.
            unsafe { RegDeleteKeyExW(from.0, &HSTRING::from(path), KEY_WOW64_64KEY.0, None) }.ok()?;
            Ok(())
        })();
        if let Err(e) = gone {
            let deleted = Tree { nodes: expected.nodes[left + 1..].to_vec() };
            let _ = fill(&top, &deleted);
            return Err(e);
        }
    }
    Ok(())
}

/// Gives a key a new name next to where it is. Fails if the name is taken.
/// Copies and then deletes. `RegRenameKey` would be one step, but on build 26300 Windows itself crashed (0x3B) both
/// times it was used here. If the PC stops in between, both keys exist and nothing is lost.
pub(crate) fn rename(branch: &Branch, name: &str) -> Result<(), Error> {
    let parts = parts(&branch.path)?;
    if !is_name(name) {
        return Err(Error::Path);
    }
    let target = Branch { machine: branch.machine, path: format!(r"{}\{name}", parts[..parts.len() - 1].join("\\")) };
    let tree = read(branch)?;
    write(&target, &tree)?;
    delete(branch, &tree).inspect_err(|_| {
        let _ = delete(&target, &tree);
    })
}

/// Never a main key such as `Software` alone.
fn parts(path: &str) -> Result<Vec<&str>, Error> {
    names(path).and_then(|names| if names.len() >= 2 { Ok(names) } else { Err(Error::Path) })
}

fn names(path: &str) -> Result<Vec<&str>, Error> {
    let names: Vec<&str> = path.split('\\').collect();
    match names.iter().all(|n| is_name(n)) {
        true => Ok(names),
        false => Err(Error::Path),
    }
}

/// One name of a key, never a path.
pub(crate) fn is_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['\\', '\0'])
}

fn hive(branch: &Branch) -> HKEY {
    if branch.machine {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    }
}

fn open(branch: &Branch, access: REG_SAM_FLAGS) -> Result<Key, Error> {
    open_along(hive(branch), &parts(&branch.path)?, access)
}

/// Proves for every part of the path that it is no link.
fn open_along(hive: HKEY, parts: &[&str], access: REG_SAM_FLAGS) -> Result<Key, Error> {
    for end in 1..parts.len() {
        drop(open_unchecked(hive, &parts[..end].join("\\"), KEY_READ)?);
    }
    open_unchecked(hive, &parts.join("\\"), access)
}

fn open_below(top: &Key, path: &str, access: REG_SAM_FLAGS) -> Result<Key, Error> {
    open_unchecked(top.0, path, access)
}

/// Opens the last part itself even if it is a link, and refuses it then.
fn open_unchecked(parent: HKEY, path: &str, access: REG_SAM_FLAGS) -> Result<Key, Error> {
    let mut key = HKEY::default();
    let link = Some(REG_OPTION_OPEN_LINK.0);
    // SAFETY: the parent is open and the path lives until the call returns.
    let code = unsafe { RegOpenKeyExW(parent, &HSTRING::from(path), link, access | KEY_WOW64_64KEY, &mut key) };
    if code == ERROR_FILE_NOT_FOUND || code == ERROR_PATH_NOT_FOUND {
        return Err(Error::Missing);
    }
    code.ok()?;
    let key = Key(key);
    let mut kind = REG_NONE;
    // SAFETY: the key is open, only the type is asked for.
    let found = unsafe { RegQueryValueExW(key.0, &HSTRING::from("SymbolicLinkValue"), None, Some(&mut kind), None, None) };
    match found.is_ok() && kind == REG_LINK {
        true => Err(Error::Link),
        false => Ok(key),
    }
}

/// `None` if the key exists already.
fn create(parent: HKEY, path: &str) -> Result<Option<Key>, Error> {
    let (mut key, mut how) = (HKEY::default(), REG_CREATE_KEY_DISPOSITION::default());
    let access = KEY_READ | KEY_WRITE | KEY_WOW64_64KEY;
    // SAFETY: the parent is open and all arguments live until the call returns.
    let code = unsafe {
        let path = HSTRING::from(path);
        RegCreateKeyExW(parent, &path, None, None, REG_OPTION_NON_VOLATILE, access, None, &mut key, Some(&mut how))
    };
    code.ok()?;
    let key = Key(key);
    Ok((how == REG_CREATED_NEW_KEY).then_some(key))
}

fn subkeys(key: &Key) -> Result<Vec<String>, Error> {
    let mut names = Vec::new();
    let mut buffer = [0u16; 512];
    loop {
        let mut length = buffer.len() as u32;
        let target = Some(PWSTR(buffer.as_mut_ptr()));
        // SAFETY: Windows writes at most `length` characters.
        let code = unsafe { RegEnumKeyExW(key.0, names.len() as u32, target, &mut length, None, None, None, None) };
        if code == ERROR_NO_MORE_ITEMS {
            return Ok(names);
        }
        code.ok()?;
        names.push(name(&buffer[..length as usize])?);
    }
}

fn values(key: &Key) -> Result<Vec<Value>, Error> {
    let mut values = Vec::new();
    let mut text = vec![0u16; 16 * 1024];
    // Exactly as large as the value. With room to spare Windows adds an end to text that has none.
    let mut data = Vec::new();
    loop {
        let (mut length, mut size, mut kind) = (text.len() as u32, data.len() as u32, 0);
        let target = (!data.is_empty()).then_some(data.as_mut_ptr());
        // SAFETY: Windows writes at most `length` characters and `size` bytes.
        let code = unsafe {
            let text = Some(PWSTR(text.as_mut_ptr()));
            RegEnumValueW(key.0, values.len() as u32, text, &mut length, None, Some(&mut kind), target, Some(&mut size))
        };
        if code == ERROR_NO_MORE_ITEMS {
            values.sort_by(|a: &Value, b| a.name.cmp(&b.name));
            return Ok(values);
        }
        if code != ERROR_MORE_DATA {
            code.ok()?;
        }
        if size as usize != data.len() {
            data = vec![0; size as usize];
            continue;
        }
        code.ok()?;
        values.push(Value { name: name(&text[..length as usize])?, kind, data: std::mem::take(&mut data) });
    }
}

fn name(wide: &[u16]) -> Result<String, Error> {
    String::from_utf16(wide).map_err(|_| Error::Name)
}

mod hex {
    use serde::{de::Error, Deserialize, Deserializer, Serializer};
    use std::fmt::Write;

    pub fn serialize<S: Serializer>(data: &[u8], s: S) -> Result<S::Ok, S::Error> {
        let mut text = String::with_capacity(data.len() * 2);
        data.iter().for_each(|b| write!(text, "{b:02x}").unwrap());
        s.serialize_str(&text)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(d)?;
        if text.len() % 2 != 0 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(D::Error::custom("not hexadecimal"));
        }
        (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).map_err(D::Error::custom)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch(name: &str) -> Branch {
        Branch { machine: false, path: format!(r"Software\JanitorTest\rename {}\{name}", std::process::id()) }
    }

    /// Takes the keys of this test away again, also when it fails.
    struct Clean;
    impl Drop for Clean {
        fn drop(&mut self) {
            for path in [branch("a").path, branch("b").path] {
                let _ = windows_registry::CURRENT_USER.remove_tree(path);
            }
            let folder = branch("a").path.rsplit_once('\\').unwrap().0.to_owned();
            let _ = windows_registry::CURRENT_USER.remove_tree(folder);
        }
    }

    #[test]
    fn a_new_name_keeps_everything_and_never_overwrites() {
        let _clean = Clean;
        let value = |name: &str, data: &[u8]| Value { name: name.into(), kind: 3, data: data.into() };
        let tree = Tree {
            nodes: vec![
                Node { path: String::new(), values: vec![value("", b"x"), value("v", &[7; 5000])] },
                Node { path: r"Sub".into(), values: vec![] },
                Node { path: r"Sub\Deep".into(), values: vec![value("n", b"")] },
            ],
        };
        write(&branch("a"), &tree).unwrap();
        rename(&branch("a"), "b").unwrap();
        assert_eq!(read(&branch("b")).unwrap(), tree);
        assert!(read(&branch("a")).is_err());

        write(&branch("a"), &tree).unwrap();
        assert!(matches!(rename(&branch("a"), "b"), Err(Error::Exists)));
        assert_eq!(read(&branch("a")).unwrap(), tree);
        assert!(matches!(rename(&branch("a"), r"c\d"), Err(Error::Path)));
    }
}
