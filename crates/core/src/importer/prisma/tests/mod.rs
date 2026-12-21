//! Prisma importer tests, one file per theme. Only what several themes share lives here.

mod indexes;
mod keys;
mod limits;
mod models;
mod native_types;
mod relations;
mod serde;
mod views;

use super::*;
use crate::pivot::types::ScalarType;

const SCHEMA: &str = r#"
    datasource db {
      provider = "postgresql"
      url      = env("DATABASE_URL")
    }
    generator client {
      provider = "prisma-client-js"
    }
    model User {
      id        Int      @id @default(autoincrement())
      email     String   @unique @db.VarChar(255)
      name      String?
      role      Role     @default(USER)
      posts     Post[]
      updatedAt DateTime @updatedAt @map("updated_at")
      @@map("users")
    }
    model Post {
      id        Int     @id @default(autoincrement())
      title     String  @db.VarChar(255)
      content   String?
      published Boolean @default(false)
      authorId  Int
      author    User    @relation(fields: [authorId], references: [id], onDelete: Cascade)
      tags      Tag[]
      @@index([title])
      @@map("posts")
    }
    model Tag {
      id    Int    @id @default(autoincrement())
      name  String @unique
      posts Post[]
      @@map("tags")
    }
    enum Role {
      USER
      ADMIN @map("admin")
    }
"#;

fn ts(precision: u8, with_timezone: bool) -> ScalarType {
    ScalarType::Timestamp {
        precision,
        with_timezone,
    }
}

fn time(precision: u8, with_timezone: bool) -> ScalarType {
    ScalarType::Time {
        precision,
        with_timezone,
    }
}
