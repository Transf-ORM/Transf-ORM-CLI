use std::path::{Path, PathBuf};

use crate::exporter::Exporter;
use crate::importer::prisma::PrismaImporter;
use crate::importer::Importer;

/// Describes an ORM known to the tool — its CLI name, file extensions,
/// and optional importer/exporter factories.
pub struct OrmDescriptor {
    /// Lowercase CLI name used with `--from` / `--to`.
    pub name: &'static str,
    /// Human-readable name for display messages.
    pub display_name: &'static str,
    /// File extensions that identify this ORM's schema files.
    pub extensions: &'static [&'static str],
    /// `true` when the extension alone is unambiguous (no confirmation needed).
    pub certain: bool,
    /// Factory for an importer, if this ORM can be used as a source.
    pub make_importer: Option<fn() -> Box<dyn Importer>>,
    /// Factory for an exporter, if this ORM can be used as a target.
    pub make_exporter: Option<fn() -> Box<dyn Exporter>>,
}

/// All ORMs known to the tool.
///
/// Adding a new ORM = adding one entry here. Nothing else changes.
pub static ORMS: &[OrmDescriptor] = &[OrmDescriptor {
    name: "prisma",
    display_name: "Prisma",
    extensions: &["prisma"],
    certain: true,
    make_importer: Some(|| Box::new(PrismaImporter)),
    make_exporter: None,
}];

/// Detect the ORM from a file path's extension.
///
/// When several ORMs share the extension, the first registered one is
/// returned; such ORMs must have `certain: false` so the user is asked to
/// confirm.
pub fn detect(path: &str) -> Option<&'static OrmDescriptor> {
    detect_in(ORMS, path)
}

fn detect_in<'a>(orms: &'a [OrmDescriptor], path: &str) -> Option<&'a OrmDescriptor> {
    let ext = std::path::Path::new(path).extension()?.to_str()?;
    let orm = orms.iter().find(|o| o.extensions.contains(&ext));
    tracing::debug!(
        path,
        ext,
        orm = orm.map(|o| o.name),
        "detected ORM from extension"
    );
    orm
}

/// Directories never searched by [`detect_in_dir`]: dependencies and build
/// output. Hidden directories (`.git`, `.next`…) are skipped too.
const IGNORED_DIRS: &[&str] = &["node_modules", "target", "dist", "build"];

/// How deep [`detect_in_dir`] looks below the starting directory
/// (`prisma/schema.prisma` is at depth 1).
const MAX_DEPTH: usize = 4;

/// A schema file found by [`detect_in_dir`].
pub struct DetectedSchema {
    /// ORM the file belongs to.
    pub orm: &'static OrmDescriptor,
    /// Path of the file, relative to the searched directory.
    pub path: PathBuf,
}

/// Finds the schema files of known ORMs in `dir` and its subdirectories.
///
/// Only ORMs whose extension is unambiguous (`certain`) are detected: a
/// `.ts` file, for instance, is not necessarily a Drizzle schema. Hidden
/// directories, dependencies and build output are skipped, and the search
/// stops a few levels deep.
///
/// # Arguments
///
/// * `dir` - Directory to search, usually the current directory
///
/// # Returns
///
/// The files found, sorted by path; empty when no ORM is detected.
/// Unreadable directories are skipped.
pub fn detect_in_dir(dir: &Path) -> Vec<DetectedSchema> {
    let mut found = Vec::new();
    collect_schemas(dir, Path::new(""), 0, &mut found);
    found.sort_by(|a, b| a.path.cmp(&b.path));
    tracing::debug!(dir = %dir.display(), count = found.len(), "detected schemas in directory");
    found
}

fn collect_schemas(root: &Path, relative: &Path, depth: usize, found: &mut Vec<DetectedSchema>) {
    let Ok(entries) = std::fs::read_dir(root.join(relative)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let path = relative.join(&name);
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            let name = name.to_string_lossy();
            if depth < MAX_DEPTH && !name.starts_with('.') && !IGNORED_DIRS.contains(&name.as_ref())
            {
                collect_schemas(root, &path, depth + 1, found);
            }
        } else if let Some(orm) = path
            .extension()
            .and_then(|ext| ext.to_str())
            .and_then(|ext| {
                ORMS.iter()
                    .find(|o| o.certain && o.extensions.contains(&ext))
            })
        {
            found.push(DetectedSchema { orm, path });
        }
    }
}

/// Find an ORM descriptor by its CLI name (case-insensitive).
pub fn find_by_name(name: &str) -> Option<&'static OrmDescriptor> {
    find_in(ORMS, name)
}

fn find_in<'a>(orms: &'a [OrmDescriptor], name: &str) -> Option<&'a OrmDescriptor> {
    let orm = orms.iter().find(|o| o.name.eq_ignore_ascii_case(name));
    tracing::debug!(name, found = orm.is_some(), "looked up ORM by name");
    orm
}

/// List CLI names of all known ORMs.
pub fn names() -> Vec<&'static str> {
    ORMS.iter().map(|o| o.name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake registry where `.ts` is shared by two ORMs, to exercise the
    /// ambiguous case that the real registry does not have yet.
    const FAKE: &[OrmDescriptor] = &[
        OrmDescriptor {
            name: "prisma",
            display_name: "Prisma",
            extensions: &["prisma"],
            certain: true,
            make_importer: None,
            make_exporter: None,
        },
        OrmDescriptor {
            name: "typeorm",
            display_name: "TypeORM",
            extensions: &["ts"],
            certain: false,
            make_importer: None,
            make_exporter: None,
        },
        OrmDescriptor {
            name: "drizzle",
            display_name: "Drizzle",
            extensions: &["ts", "mts"],
            certain: false,
            make_importer: None,
            make_exporter: None,
        },
    ];

    // ── detect ──────────────────────────────────────────────────────────────

    #[test]
    fn detect_known_extension() {
        let orm = detect("schema.prisma").expect("prisma should be detected");
        assert_eq!(orm.name, "prisma");
        assert!(orm.certain);
    }

    #[test]
    fn detect_known_extension_in_nested_path() {
        let orm = detect("some/dir/prisma/schema.prisma").expect("prisma should be detected");
        assert_eq!(orm.name, "prisma");
    }

    #[test]
    fn detect_unknown_extension() {
        assert!(detect("schema.unknown").is_none());
        assert!(detect("schema.prisma.bak").is_none());
    }

    #[test]
    fn detect_without_extension() {
        assert!(detect("schema").is_none());
        assert!(detect("prisma").is_none());
        assert!(detect(".prisma").is_none(), "a dotfile has no extension");
        assert!(detect("").is_none());
    }

    #[test]
    fn detect_ambiguous_extension_is_not_certain() {
        let orm = detect_in(FAKE, "entities.ts").expect(".ts should be detected");
        assert!(!orm.certain, "a shared extension must require confirmation");
    }

    #[test]
    fn detect_ambiguous_extension_returns_first_registered() {
        assert_eq!(detect_in(FAKE, "entities.ts").unwrap().name, "typeorm");
        assert_eq!(detect_in(FAKE, "schema.mts").unwrap().name, "drizzle");
    }

    /// Extensions shared by several ORMs where at least one is marked `certain`.
    fn certain_shared_extensions(orms: &[OrmDescriptor]) -> Vec<&'static str> {
        let mut bad = Vec::new();
        for orm in orms.iter().filter(|o| o.certain) {
            for ext in orm.extensions {
                let shared = orms.iter().filter(|o| o.extensions.contains(ext)).count() > 1;
                if shared && !bad.contains(ext) {
                    bad.push(*ext);
                }
            }
        }
        bad
    }

    /// Guards the registry itself: an extension shared by several ORMs
    /// cannot be marked `certain`, or the CLI would silently pick one.
    #[test]
    fn shared_extensions_are_never_certain() {
        assert_eq!(certain_shared_extensions(ORMS), Vec::<&str>::new());
        assert_eq!(certain_shared_extensions(FAKE), Vec::<&str>::new());
    }

    #[test]
    fn certain_shared_extension_is_reported() {
        const BAD: &[OrmDescriptor] = &[
            OrmDescriptor {
                name: "a",
                display_name: "A",
                extensions: &["ts"],
                certain: true,
                make_importer: None,
                make_exporter: None,
            },
            OrmDescriptor {
                name: "b",
                display_name: "B",
                extensions: &["ts"],
                certain: false,
                make_importer: None,
                make_exporter: None,
            },
        ];
        assert_eq!(certain_shared_extensions(BAD), vec!["ts"]);
    }

    // ── find_by_name ────────────────────────────────────────────────────────

    #[test]
    fn find_by_name_exact() {
        assert_eq!(find_by_name("prisma").unwrap().display_name, "Prisma");
    }

    #[test]
    fn find_by_name_is_case_insensitive() {
        for name in ["PRISMA", "Prisma", "pRiSmA"] {
            let orm = find_by_name(name).unwrap_or_else(|| panic!("{name} should be found"));
            assert_eq!(orm.name, "prisma");
        }
    }

    #[test]
    fn find_by_name_unknown_returns_none() {
        assert!(find_by_name("doctrine").is_none());
        assert!(find_by_name("").is_none());
        assert!(find_by_name(" prisma").is_none(), "names are not trimmed");
        assert!(
            find_by_name("Prisma ORM").is_none(),
            "display names do not match"
        );
    }

    #[test]
    fn find_in_picks_the_right_entry() {
        assert_eq!(find_in(FAKE, "DRIZZLE").unwrap().name, "drizzle");
        assert!(find_in(FAKE, "sequelize").is_none());
    }

    // ── names ───────────────────────────────────────────────────────────────

    #[test]
    fn names_contains_every_registered_orm() {
        let names = names();
        assert_eq!(names.len(), ORMS.len());
        for orm in ORMS {
            assert!(names.contains(&orm.name), "{} is missing", orm.name);
        }
        assert!(names.contains(&"prisma"));
    }

    #[test]
    fn names_are_lowercase_unique_and_findable() {
        let names = names();
        for (i, name) in names.iter().enumerate() {
            assert_eq!(*name, name.to_lowercase(), "CLI names must be lowercase");
            assert!(!names[..i].contains(name), "duplicate ORM name `{name}`");
            assert_eq!(find_by_name(name).unwrap().name, *name);
        }
    }

    // ── detect_in_dir ───────────────────────────────────────────────────────

    /// Creates an empty directory unique to `name`, removed first if it exists.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("transf-orm-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(dir: &Path, path: &str) {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }

    fn paths(found: &[DetectedSchema]) -> Vec<PathBuf> {
        found.iter().map(|s| s.path.clone()).collect()
    }

    #[test]
    fn detect_in_dir_finds_nested_schemas_sorted() {
        let dir = temp_dir("nested");
        touch(&dir, "prisma/schema.prisma");
        touch(&dir, "a.prisma");
        touch(&dir, "src/index.ts");

        let found = detect_in_dir(&dir);
        assert_eq!(
            paths(&found),
            [
                PathBuf::from("a.prisma"),
                Path::new("prisma").join("schema.prisma")
            ]
        );
        assert!(found.iter().all(|s| s.orm.name == "prisma"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn detect_in_dir_skips_ignored_hidden_and_deep_dirs() {
        let dir = temp_dir("ignored");
        touch(&dir, "node_modules/pkg/schema.prisma");
        touch(&dir, ".git/schema.prisma");
        touch(&dir, "a/b/c/d/e/schema.prisma");

        assert!(detect_in_dir(&dir).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn detect_in_dir_on_missing_dir_is_empty() {
        assert!(detect_in_dir(Path::new("/nonexistent/transf-orm")).is_empty());
    }
}
