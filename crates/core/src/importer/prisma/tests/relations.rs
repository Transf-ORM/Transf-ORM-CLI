//! Foreign keys, one-to-one, one-to-many and many-to-many relations.

use super::*;
use crate::pivot::relation::{ReferentialAction, RelationKind};

#[test]
fn post_has_foreign_key_and_index() {
    let schema = parse_schema(SCHEMA).unwrap();
    let post = &schema.tables[1];
    let fk = post
        .foreign_keys
        .iter()
        .find(|fk| fk.referenced_table == "User")
        .unwrap();
    assert_eq!(fk.columns, ["authorId"]);
    assert_eq!(fk.referenced_columns, ["id"]);
    assert_eq!(fk.on_delete, Some(ReferentialAction::Cascade));
    assert!(post
        .indexes
        .iter()
        .any(|i| i.columns.iter().any(|c| c.column == "title")));
}

#[test]
fn implicit_m2m_post_tag() {
    let schema = parse_schema(SCHEMA).unwrap();
    let post = &schema.tables[1];
    let m2m = post
        .relations
        .iter()
        .find(|r| matches!(&r.kind, RelationKind::ManyToMany { implicit, .. } if *implicit));
    assert!(m2m.is_some(), "Post should have an implicit M2M relation");
}

#[test]
fn named_relation_cardinality() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id            Int    @id
          writtenPosts  Post[] @relation("WrittenPosts")
          favoritePosts Post[] @relation("FavoritePosts")
        }
        model Post {
          id              Int  @id
          authorId        Int
          favoritedById   Int?
          author          User  @relation("WrittenPosts",  fields: [authorId],      references: [id])
          favoritedBy     User? @relation("FavoritePosts", fields: [favoritedById], references: [id])
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let post = &schema.tables[1];
    // Both FKs present
    assert_eq!(post.foreign_keys.len(), 2);
    // Both relations present and named
    let written = post
        .relations
        .iter()
        .find(|r| r.name.as_deref() == Some("WrittenPosts"));
    let favorite = post
        .relations
        .iter()
        .find(|r| r.name.as_deref() == Some("FavoritePosts"));
    assert!(
        written.is_some(),
        "WrittenPosts relation must exist on Post"
    );
    assert!(
        favorite.is_some(),
        "FavoritePosts relation must exist on Post"
    );
}

#[test]
fn relation_map_populates_fk_name() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Post {
          id       Int  @id
          authorId Int
          author   User @relation(fields: [authorId], references: [id], map: "fk_posts_author")
        }
        model User { id Int @id posts Post[] }
    "#;
    let schema = parse_schema(input).unwrap();
    let post = schema.tables.iter().find(|t| t.name == "Post").unwrap();
    let fk = post
        .foreign_keys
        .iter()
        .find(|fk| fk.referenced_table == "User")
        .unwrap();
    assert_eq!(fk.name.as_deref(), Some("fk_posts_author"));
}

#[test]
fn relation_without_map_has_no_fk_name() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Post {
          id       Int  @id
          authorId Int
          author   User @relation(fields: [authorId], references: [id])
        }
        model User { id Int @id posts Post[] }
    "#;
    let schema = parse_schema(input).unwrap();
    let post = schema.tables.iter().find(|t| t.name == "Post").unwrap();
    let fk = post
        .foreign_keys
        .iter()
        .find(|fk| fk.referenced_table == "User")
        .unwrap();
    assert_eq!(fk.name, None);
}

/// Kinds of the relations of `table` towards `other`, by relation name.
fn relation_kinds<'a>(
    schema: &'a crate::pivot::Schema,
    table: &str,
    other: &str,
) -> Vec<(Option<&'a str>, &'a RelationKind)> {
    schema
        .tables
        .iter()
        .find(|t| t.name == table)
        .unwrap()
        .relations
        .iter()
        .filter(|r| r.from_table == other || r.to_table == other)
        .map(|r| (r.name.as_deref(), &r.kind))
        .collect()
}

#[test]
fn one_to_many_has_the_same_kind_on_both_sides() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id    Int    @id
          posts Post[]
        }
        model Post {
          id       Int  @id
          authorId Int
          author   User @relation(fields: [authorId], references: [id])
        }
    "#;
    let schema = parse_schema(input).unwrap();
    for (table, other) in [("User", "Post"), ("Post", "User")] {
        assert_eq!(
            relation_kinds(&schema, table, other),
            vec![(None, &RelationKind::OneToMany)],
            "{table} → {other}"
        );
    }
}

#[test]
fn one_to_one_has_the_same_kind_on_both_sides() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id      Int      @id
          profile Profile?
        }
        model Profile {
          id     Int  @id
          userId Int  @unique
          user   User @relation(fields: [userId], references: [id])
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let one_to_one = RelationKind::OneToOne {
        owner_table: "Profile".to_string(),
    };
    for (table, other) in [("User", "Profile"), ("Profile", "User")] {
        assert_eq!(
            relation_kinds(&schema, table, other),
            vec![(None, &one_to_one)],
            "{table} → {other}"
        );
    }
}

#[test]
fn named_relations_between_the_same_models_keep_their_own_kind() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id          Int     @id
          posts       Post[]  @relation("Written")
          pinnedPost  Post?   @relation("Pinned")
        }
        model Post {
          id       Int   @id
          authorId Int
          pinnerId Int?  @unique
          author   User  @relation("Written", fields: [authorId], references: [id])
          pinner   User? @relation("Pinned",  fields: [pinnerId], references: [id])
        }
    "#;
    let schema = parse_schema(input).unwrap();
    let pinned = RelationKind::OneToOne {
        owner_table: "Post".to_string(),
    };
    for (table, other) in [("User", "Post"), ("Post", "User")] {
        let mut kinds = relation_kinds(&schema, table, other);
        kinds.sort_by_key(|(name, _)| *name);
        assert_eq!(
            kinds,
            vec![
                (Some("Pinned"), &pinned),
                (Some("Written"), &RelationKind::OneToMany)
            ],
            "{table} → {other}"
        );
    }
}

#[test]
fn self_relation_is_one_to_many() {
    let input = r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model Comment {
          id       Int       @id
          parentId Int?
          parent   Comment?  @relation("Replies", fields: [parentId], references: [id])
          replies  Comment[] @relation("Replies")
        }
    "#;
    let schema = parse_schema(input).unwrap();
    assert_eq!(
        relation_kinds(&schema, "Comment", "Comment"),
        vec![(Some("Replies"), &RelationKind::OneToMany)]
    );
}

#[test]
fn test_prisma_relation_kinds() {
    let schema = parse_schema(include_str!("../../../../../../test.prisma")).unwrap();
    let profile = RelationKind::OneToOne {
        owner_table: "Profile".to_string(),
    };
    for table in &schema.tables {
        for r in &table.relations {
            let expected_one_to_one = (r.from_table == "User" && r.to_table == "Profile")
                || (r.from_table == "Profile" && r.to_table == "User");
            match &r.kind {
                RelationKind::ManyToMany { .. } => {}
                kind if expected_one_to_one => assert_eq!(kind, &profile),
                kind => assert_eq!(
                    kind,
                    &RelationKind::OneToMany,
                    "{}: {} → {}",
                    table.name,
                    r.from_table,
                    r.to_table
                ),
            }
        }
    }
}

/// Implicit many-to-many relations of `table`, as `(name, junction, other table)`.
fn m2m_of(schema: &crate::pivot::Schema, table: &str) -> Vec<(Option<String>, String, String)> {
    schema
        .tables
        .iter()
        .find(|t| t.name == table)
        .unwrap()
        .relations
        .iter()
        .filter_map(|r| match &r.kind {
            RelationKind::ManyToMany { junction, implicit } => {
                assert!(implicit);
                Some((r.name.clone(), junction.table.clone(), r.to_table.clone()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn named_implicit_many_to_many_is_kept() {
    let schema = parse_schema(
        r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id    Int    @id
          posts Post[]
          liked Post[] @relation("Likes")
        }
        model Post {
          id       Int    @id
          authorId Int
          author   User   @relation(fields: [authorId], references: [id])
          likers   User[] @relation("Likes")
        }
        "#,
    )
    .unwrap();
    let expected = (Some("Likes".to_string()), "_Likes".to_string());
    let user = m2m_of(&schema, "User");
    assert_eq!(user.len(), 1);
    assert_eq!((user[0].0.clone(), user[0].1.clone()), expected);
    assert_eq!(user[0].2, "Post");
    let post = m2m_of(&schema, "Post");
    assert_eq!(post.len(), 1);
    assert_eq!((post[0].0.clone(), post[0].1.clone()), expected);
    assert_eq!(post[0].2, "User");
    // The one-to-many is still there, on both sides.
    for t in ["User", "Post"] {
        let table = schema.tables.iter().find(|x| x.name == t).unwrap();
        assert!(table
            .relations
            .iter()
            .any(|r| matches!(r.kind, RelationKind::OneToMany)));
    }
}

#[test]
fn unnamed_implicit_many_to_many_keeps_default_junction_name() {
    let schema = parse_schema(SCHEMA).unwrap();
    assert_eq!(
        m2m_of(&schema, "Post"),
        [(None, "_PostToTag".to_string(), "Tag".to_string())]
    );
    assert_eq!(m2m_of(&schema, "Tag").len(), 1);
}

#[test]
fn self_implicit_many_to_many_is_kept_once() {
    let schema = parse_schema(
        r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model User {
          id         Int    @id
          followedBy User[] @relation("UserFollows")
          following  User[] @relation("UserFollows")
        }
        "#,
    )
    .unwrap();
    assert_eq!(
        m2m_of(&schema, "User"),
        [(
            Some("UserFollows".to_string()),
            "_UserFollows".to_string(),
            "User".to_string()
        )]
    );
}

#[test]
fn list_fields_with_different_relation_names_are_not_many_to_many() {
    let schema = parse_schema(
        r#"
        datasource db { provider = "postgresql" url = env("DATABASE_URL") }
        model A {
          id Int @id
          bs B[] @relation("X")
        }
        model B {
          id Int @id
          as A[] @relation("Y")
        }
        "#,
    )
    .unwrap();
    assert!(m2m_of(&schema, "A").is_empty());
    assert!(m2m_of(&schema, "B").is_empty());
}
