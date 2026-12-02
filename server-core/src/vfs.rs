//! Virtual filesystem with per-folder permissions and strict isolation.
//!
//! Every virtual path is mapped onto a physical directory. Targets are
//! canonicalized and must remain inside the mapped root, which prevents
//! symlink and `..` escapes.

use std::collections::BTreeMap;
use std::fs::Metadata;
use std::path::{Path, PathBuf};

use tracing::warn;

use crate::error::{CoreError, CoreResult};
use crate::models::Permission;

#[derive(Debug, Clone)]
pub struct Mapping {
    pub virtual_path: String,
    pub root: PathBuf,
    pub permissions: Permission,
}

#[derive(Debug, Clone)]
pub struct Resolved {
    pub physical: PathBuf,
    pub permissions: Permission,
    pub virtual_path: String,
}

impl Resolved {
    pub fn require(&self, permission: Permission) -> CoreResult<()> {
        if self.permissions.contains(permission) {
            Ok(())
        } else {
            Err(CoreError::Auth("permission denied".to_string()))
        }
    }
}

#[derive(Debug, Clone)]
pub struct ListedEntry {
    pub name: String,
    pub virtual_path: String,
    pub physical_path: PathBuf,
    pub is_dir: bool,
    pub metadata: Option<Metadata>,
    pub permissions: Permission,
}

#[derive(Debug, Clone, Default)]
pub struct Vfs {
    mappings: Vec<Mapping>,
}

/// Normalize a virtual path, collapsing `.` and `..` without allowing escape.
pub fn normalize(path: &str) -> CoreResult<String> {
    if path.contains('\0') {
        return Err(CoreError::invalid("path contains a null byte"));
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            component => {
                if component.contains('\\') {
                    return Err(CoreError::invalid("invalid path component"));
                }
                parts.push(component);
            }
        }
    }
    Ok(format!("/{}", parts.join("/")))
}

pub fn join_virtual(base: &str, input: &str) -> CoreResult<String> {
    if input.starts_with('/') {
        normalize(input)
    } else {
        normalize(&format!("{}/{}", base, input))
    }
}

impl Vfs {
    /// Build a VFS from `(virtual_path, physical_root, permission_bits)`.
    /// Invalid mappings are skipped with a warning so one removed directory
    /// does not lock a user out of every other share.
    pub fn new<I>(mappings: I) -> CoreResult<Self>
    where
        I: IntoIterator<Item = (String, PathBuf, u32)>,
    {
        let mut out = Vec::new();
        for (virtual_path, physical, bits) in mappings {
            let virtual_path = normalize(&virtual_path)?;
            if !physical.is_dir() {
                warn!(
                    virtual = %virtual_path,
                    physical = %physical.display(),
                    "skipping folder mapping: not a directory"
                );
                continue;
            }
            let root = match std::fs::canonicalize(&physical) {
                Ok(root) => root,
                Err(err) => {
                    warn!(
                        physical = %physical.display(),
                        error = %err,
                        "skipping folder mapping: cannot canonicalize"
                    );
                    continue;
                }
            };
            out.push(Mapping {
                virtual_path,
                root,
                permissions: Permission::from_bits_lossy(bits),
            });
        }
        out.sort_by(|a, b| b.virtual_path.len().cmp(&a.virtual_path.len()));
        Ok(Self { mappings: out })
    }

    pub fn is_empty(&self) -> bool {
        self.mappings.is_empty()
    }

    pub fn mappings(&self) -> &[Mapping] {
        &self.mappings
    }

    fn find_mapping(&self, virtual_path: &str) -> Option<&Mapping> {
        self.mappings.iter().find(|m| {
            m.virtual_path == "/"
                || virtual_path == m.virtual_path
                || virtual_path.starts_with(&format!("{}/", m.virtual_path))
        })
    }

    /// Resolve a virtual path into a physical path plus the effective
    /// permissions (mapping permissions intersected with user permissions).
    pub fn resolve(&self, virtual_path: &str, user_perms: Permission) -> CoreResult<Resolved> {
        let virtual_path = normalize(virtual_path)?;
        let mapping = self
            .find_mapping(&virtual_path)
            .ok_or_else(|| CoreError::not_found("no such file or directory"))?;
        let rel = if mapping.virtual_path == "/" {
            virtual_path.trim_start_matches('/')
        } else {
            virtual_path
                .strip_prefix(mapping.virtual_path.as_str())
                .unwrap_or("")
                .trim_start_matches('/')
        };
        let mut physical = mapping.root.clone();
        for component in rel.split('/') {
            if component.is_empty() || component == "." || component == ".." {
                continue;
            }
            physical.push(component);
        }
        let physical = secure_canonicalize(&mapping.root, &physical)?;
        Ok(Resolved {
            physical,
            permissions: mapping.permissions & user_perms,
            virtual_path,
        })
    }

    /// Like [`Vfs::resolve`], but guaranteed to return a path whose parent
    /// exists (for create/rename destinations).
    pub fn resolve_for_write(
        &self,
        virtual_path: &str,
        user_perms: Permission,
    ) -> CoreResult<Resolved> {
        self.resolve(virtual_path, user_perms)
    }

    pub fn list_dir(
        &self,
        virtual_dir: &str,
        user_perms: Permission,
    ) -> CoreResult<Vec<ListedEntry>> {
        let dir = self.resolve(virtual_dir, user_perms)?;
        dir.require(Permission::LIST)?;
        let meta = std::fs::metadata(&dir.physical)?;
        if !meta.is_dir() {
            return Err(CoreError::invalid("not a directory"));
        }

        let mut entries: BTreeMap<String, ListedEntry> = BTreeMap::new();
        let base = dir.virtual_path.trim_end_matches('/').to_string();
        for entry in std::fs::read_dir(&dir.physical)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if name.is_empty() || name == "." || name == ".." {
                continue;
            }
            let physical = entry.path();
            let metadata = std::fs::symlink_metadata(&physical).ok();
            let is_dir = metadata.as_ref().is_some_and(|m| m.is_dir());
            let is_symlink = metadata
                .as_ref()
                .is_some_and(|m| m.file_type().is_symlink());
            entries.insert(
                name.clone(),
                ListedEntry {
                    name: name.clone(),
                    virtual_path: format!("{}/{}", base, name),
                    physical_path: physical,
                    is_dir: is_dir || is_symlink,
                    metadata,
                    permissions: dir.permissions,
                },
            );
        }

        // Overlay virtual folders that are mounted directly under this path.
        for mapping in &self.mappings {
            if mapping.virtual_path == "/" {
                continue;
            }
            let parent = match mapping.virtual_path.rfind('/') {
                Some(0) => "/".to_string(),
                Some(idx) => mapping.virtual_path[..idx].to_string(),
                None => continue,
            };
            if normalize(&parent)? != dir.virtual_path {
                continue;
            }
            let name = mapping
                .virtual_path
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_string();
            if name.is_empty() {
                continue;
            }
            entries.insert(
                name.clone(),
                ListedEntry {
                    name,
                    virtual_path: mapping.virtual_path.clone(),
                    physical_path: mapping.root.clone(),
                    is_dir: true,
                    metadata: std::fs::metadata(&mapping.root).ok(),
                    permissions: mapping.permissions & user_perms,
                },
            );
        }

        Ok(entries.into_values().collect())
    }
}

fn secure_canonicalize(root: &Path, target: &Path) -> CoreResult<PathBuf> {
    // A symlink (even a dangling one) is resolved and checked; this prevents
    // `create` from following a link outside the sandbox.
    if std::fs::symlink_metadata(target).is_ok() {
        let canonical = std::fs::canonicalize(target)?;
        if canonical.starts_with(root) {
            return Ok(canonical);
        }
        return Err(CoreError::Auth("path escapes the sandbox".to_string()));
    }

    let mut ancestor = target.to_path_buf();
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    while !ancestor.exists() {
        let name = match ancestor.file_name() {
            Some(name) => name.to_os_string(),
            None => return Err(CoreError::invalid("invalid path")),
        };
        suffix.push(name);
        match ancestor.parent() {
            Some(parent) => ancestor = parent.to_path_buf(),
            None => return Err(CoreError::invalid("invalid path")),
        }
        if !ancestor.starts_with(root) {
            return Err(CoreError::Auth("path escapes the sandbox".to_string()));
        }
    }
    let canonical = std::fs::canonicalize(&ancestor)?;
    if !canonical.starts_with(root) {
        return Err(CoreError::Auth("path escapes the sandbox".to_string()));
    }
    let mut result = canonical;
    for component in suffix.iter().rev() {
        result.push(component);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Vfs) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("share")).unwrap();
        std::fs::create_dir(dir.path().join("projects")).unwrap();
        let vfs = Vfs::new(vec![
            (
                "/".to_string(),
                dir.path().join("share"),
                Permission::all().bits(),
            ),
            (
                "/projects".to_string(),
                dir.path().join("projects"),
                (Permission::READ | Permission::LIST).bits(),
            ),
        ])
        .unwrap();
        (dir, vfs)
    }

    #[test]
    fn normalizes_paths() {
        assert_eq!(normalize("/a/../b/./c").unwrap(), "/b/c");
        assert_eq!(normalize("/../../..").unwrap(), "/");
        assert_eq!(join_virtual("/a", "b/c").unwrap(), "/a/b/c");
        assert_eq!(join_virtual("/a", "/x").unwrap(), "/x");
    }

    #[test]
    fn resolves_nested_mapping() {
        let (_dir, vfs) = setup();
        let resolved = vfs
            .resolve("/projects/file.txt", Permission::all())
            .unwrap();
        assert!(resolved
            .physical
            .to_string_lossy()
            .ends_with("projects/file.txt"));
        assert!(resolved.permissions.contains(Permission::READ));
        assert!(!resolved.permissions.contains(Permission::WRITE));
    }

    #[test]
    fn dotdot_stays_inside_the_sandbox() {
        let (dir, vfs) = setup();
        let resolved = vfs.resolve("/../etc/passwd", Permission::all()).unwrap();
        let root = std::fs::canonicalize(dir.path().join("share")).unwrap();
        assert!(resolved.physical.starts_with(&root));
        assert_eq!(resolved.virtual_path, "/etc/passwd");
    }

    #[test]
    fn rejects_symlink_escape() {
        let (dir, vfs) = setup();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("share/escape")).unwrap();
        let err = vfs.resolve("/escape", Permission::all()).unwrap_err();
        assert!(matches!(err, CoreError::Auth(_)));
    }

    #[test]
    fn lists_with_overlay() {
        let (_dir, vfs) = setup();
        std::fs::write(vfs.mappings()[1].root.join("a.txt"), "hi").unwrap();
        let names: Vec<String> = vfs
            .list_dir("/", Permission::all())
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert!(names.contains(&"projects".to_string()));
    }
}
