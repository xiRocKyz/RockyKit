use super::*;
use sha2::{Digest, Sha256};
use std::ptr::null;

#[derive(Clone, Copy)]
pub(super) enum Root {
    User,
    Machine,
    Wow,
}
impl Root {
    pub(super) const ALL: [Self; 3] = [Self::User, Self::Machine, Self::Wow];
    pub(super) fn base(self) -> &'static str {
        match self {
            Self::Wow => r"Software\WOW6432Node",
            _ => "Software",
        }
    }
    fn hive(self) -> HKEY {
        match self {
            Self::User => HKEY_CURRENT_USER,
            _ => HKEY_LOCAL_MACHINE,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::User => "HKCU",
            _ => "HKLM",
        }
    }
}

// Open each segment separately so a registry symbolic link cannot redirect
// a product path to an unrelated key. Never request a writable parent.
pub(super) fn open(root: Root, path: &str, access: u32) -> Option<Key> {
    if path.len() > MAX_PATH || !path.strip_prefix(root.base())?.starts_with('\\') {
        return None;
    }
    let mut current = None::<Key>;
    let mut parts = path.split('\\').peekable();
    while let Some(part) = parts.next() {
        if !segment(part) {
            return None;
        }
        let parent = current.as_ref().map_or(root.hive(), |k| k.0);
        let rights = if parts.peek().is_none() {
            access
        } else {
            KEY_READ
        };
        let mut raw = null_mut();
        if unsafe {
            RegOpenKeyExW(
                parent,
                wide(part).as_ptr(),
                REG_OPTION_OPEN_LINK,
                rights | KEY_QUERY_VALUE,
                &mut raw,
            )
        } != 0
        {
            return None;
        }
        let key = Key(raw);
        let mut ty = 0;
        match unsafe {
            RegQueryValueExW(
                key.0,
                wide("SymbolicLinkValue").as_ptr(),
                null(),
                &mut ty,
                null_mut(),
                null_mut(),
            )
        } {
            ERROR_FILE_NOT_FOUND => {}
            0 if ty != REG_LINK => {}
            _ => return None,
        }
        current = Some(key);
    }
    current
}
fn counts(k: &Key) -> Option<(u32, u32)> {
    let (mut children, mut values) = (0, 0);
    let code = unsafe {
        RegQueryInfoKeyW(
            k.0,
            null_mut(),
            null_mut(),
            null(),
            &mut children,
            null_mut(),
            null_mut(),
            &mut values,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    (code == 0).then_some((children, values))
}
const VALUE_LIMIT: usize = 64 * 1024;
fn digest(k: &Key, name: &str, budget: &mut usize) -> Option<[u8; 32]> {
    let name = wide(name);
    let (mut size, mut ty) = (0, 0);
    if unsafe { RegQueryValueExW(k.0, name.as_ptr(), null(), &mut ty, null_mut(), &mut size) } != 0
        || size as usize > VALUE_LIMIT
    {
        return None;
    }
    *budget = budget.checked_sub(size as usize)?;
    let mut bytes = vec![0u8; size as usize];
    if unsafe {
        RegQueryValueExW(
            k.0,
            name.as_ptr(),
            null(),
            &mut ty,
            bytes.as_mut_ptr(),
            &mut size,
        )
    } != 0
        || ty == REG_LINK
        || size as usize != bytes.len()
    {
        return None;
    }
    Some(
        Sha256::new()
            .chain_update(ty.to_le_bytes())
            .chain_update(&bytes)
            .finalize()
            .into(),
    )
}
pub(super) struct Entry {
    root: Root,
    path: String,
    value: Option<(String, [u8; 32])>,
}
impl Entry {
    pub(super) fn labels(&self) -> (&'static str, String, String, String) {
        let path = format!(r"{}\{}", self.root.label(), self.path);
        match &self.value {
            Some((name, _)) => (
                "Registry value",
                if name.is_empty() {
                    "(Default)".into()
                } else {
                    name.clone()
                },
                path,
                String::new(),
            ),
            None => (
                "Registry key",
                self.path.rsplit('\\').next().unwrap_or("").into(),
                path,
                String::new(),
            ),
        }
    }
    pub(super) fn remove(&self) -> bool {
        let rights = if self.value.is_some() {
            KEY_SET_VALUE
        } else {
            DELETE
        };
        let Some(k) = open(self.root, &self.path, rights) else {
            return false;
        };
        if let Some((name, expected)) = &self.value {
            let mut budget = VALUE_LIMIT;
            digest(&k, name, &mut budget) == Some(*expected)
                && unsafe { RegDeleteValueW(k.0, wide(name).as_ptr()) == 0 }
        } else {
            // No recursive registry deletion. Address only the verified open handle.
            counts(&k) == Some((0, 0)) && unsafe { RegDeleteKeyW(k.0, wide("").as_ptr()) == 0 }
        }
    }
}
impl Scan {
    pub(super) fn registry(&mut self, root: Root, path: &str, depth: u8, stop: &AtomicBool) {
        if self.items.len() >= LIMIT / 2 || !self.room(depth, stop) {
            self.limited = true;
            return;
        }
        let Some(k) = open(root, path, KEY_READ) else {
            return;
        };
        let Some((children, values)) = counts(&k) else {
            self.limited = true;
            return;
        };
        let item = |depth, value| Candidate {
            depth,
            target: Target::Registry(Entry {
                root,
                path: path.into(),
                value,
            }),
        };
        self.items.push(item(depth, None));
        for i in 0..values {
            if self.items.len() >= LIMIT / 2 || !self.room(depth + 1, stop) {
                self.limited = true;
                return;
            }
            let Some(name) = k.name(i, false).filter(|n| {
                n.len() <= 256 && !n.chars().any(char::is_control) && !n.contains('\u{fffd}')
            }) else {
                self.limited = true;
                continue;
            };
            let Some(hash) = digest(&k, &name, &mut self.registry_bytes) else {
                self.limited = true;
                continue;
            };
            self.items.push(item(depth + 1, Some((name, hash))));
        }
        for i in 0..children {
            if self.items.len() >= LIMIT / 2
                || self.visited >= 4096
                || depth >= DEPTH
                || stop.load(Ordering::Relaxed)
            {
                self.limited = true;
                break;
            }
            let Some(child) = k
                .name(i, true)
                .filter(|n| segment(n) && !n.contains('\u{fffd}'))
            else {
                self.limited = true;
                break;
            };
            self.registry(root, &format!(r"{path}\{child}"), depth + 1, stop);
        }
    }
}
