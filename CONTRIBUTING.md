# Contributing to Transf-ORM-CLI

Thank you for your interest in contributing to Transf-ORM-CLI! We welcome contributions from the community. This document provides guidelines and instructions for contributing.

## Table of Contents

- [Getting Started](#getting-started)
- [Development Setup](#development-setup)
- [Workflow](#workflow)
- [Creating an Issue](#creating-an-issue)
- [Making Changes](#making-changes)
- [Testing](#testing)
- [Submitting Changes](#submitting-changes)
- [Review Criteria](#review-criteria)
- [Code Guidelines](#code-guidelines)
- [Reporting Issues](#reporting-issues)
- [Security Issues](#security-issues)
- [License](#license)

## Getting Started

### Internal Contributors

Team members with repository write access work directly in the main repository. Do not fork it for internal tasks.

```bash
git clone https://github.com/Transf-ORM/Transf-ORM-CLI.git
cd Transf-ORM-CLI
git switch dev
git pull --ff-only origin dev
```

### External Contributors

1. **Fork the repository** - Click the "Fork" button on GitHub.
2. **Clone your fork** - `git clone https://github.com/YOUR-USERNAME/Transf-ORM-CLI.git`.
3. **Add the upstream remote** - `git remote add upstream https://github.com/Transf-ORM/Transf-ORM-CLI.git`.
4. **Fetch the development branch** - `git fetch upstream dev`.

External contributors push their work to their fork (`origin`) and propose a pull request targeting the project's `dev` branch.

## Development Setup

### Prerequisites

- Rust 1.70.0 or later
- Cargo
- Git

### Setting up your environment

After cloning the repository as described above:

```bash
cd Transf-ORM-CLI

# Build the project
cargo build

# Run tests
cargo test

# Check code formatting
cargo fmt --check

# Run clippy (linter)
cargo clippy
```

## Workflow

Every development task is tracked in a GitHub issue and, for internal work, in GitHub Projects.

- **One branch = one issue.** Keep each branch and pull request focused on a single issue.
- Internal contributors create branches from `dev` and push them directly to `origin` (the main repository).
- Feature, bug-fix, documentation, and refactor pull requests target `dev`.
- Every pull request to `dev` must be reviewed and approved by someone other than its author.
- Changes reach `main` through a pull request from `dev` to `main`, reviewed and approved by `nitrached`.
- Do not merge a pull request until its acceptance criteria, verification steps, and required checks have passed.

For the full process, see the [Issue Creation Process wiki page](https://github.com/Transf-ORM/Transf-ORM-CLI/wiki/Issue-Process).

## Creating an Issue

1. **Check for duplicates** in [GitHub Issues](https://github.com/Transf-ORM/Transf-ORM-CLI/issues).
2. **Choose the appropriate issue template:** `[BUG]`, `[FEATURE]`, `[REFACTOR]`, `[DOC]`, or `[DESIGN]`.
3. **Write a specific title and description** explaining the problem, context, and proposed change. Include reproduction steps and environment details for bugs.
4. **List dependencies** using issue references (for example, `Blocked by: #42`), or leave the field empty if there are none.
5. **Add measurable acceptance criteria** using `- [ ]` checkboxes. Each criterion must be verifiable by a reviewer.
6. **Provide a verification guide** in the issue or associated pull request, including prerequisites (if any), steps or commands, and the expected results. Follow the guide from the PR branch to validate the change.
7. **Assign and track the issue** in GitHub Projects when applicable.

Never report security vulnerabilities in public issues; use the [Security Policy](SECURITY.md).

## Making Changes

### Internal Contributors

1. Start from an up-to-date `dev` branch:

   ```bash
   git switch dev
   git pull --ff-only origin dev
   git switch -c feature/123-short-description
   ```

2. Make changes only for the issue associated with your branch.
3. Keep commits clean and descriptive, following the conventions below.
4. When needed, update your branch from `origin/dev` rather than from `main`.

### External Contributors

1. Fetch the latest development branch: `git fetch upstream dev`.
2. Create your issue branch from it: `git switch -c feature/123-short-description upstream/dev`.
3. Make focused changes and commit them.
4. When needed, update your work against the development branch: `git rebase upstream/dev`.
5. Push your branch to your fork (`origin`) and open a PR against the project's `dev` branch.

## Testing

Code contributions must include relevant tests. Documentation-only changes should have their content, links, and examples checked. Before submitting code changes:

```bash
# Run all tests
cargo test

# Run tests with output
cargo test -- --nocapture

# Test a specific module
cargo test module_name

# Check formatting and lints
cargo fmt --check
cargo clippy
```

Include any issue-specific test steps in the verification guide, with their expected results.

## Submitting Changes

1. **Push your branch** - Internal contributors push to the main repository (`origin`); external contributors push to their fork (`origin`).
2. **Create a Pull Request** - Select the main repository's `dev` branch as the target.
3. **Fill in the PR template** - Describe what changed and why, select the type of change, and reference the related issue.
4. **Provide verification steps** - State the commands or manual checks and their expected results in the issue or PR.
5. **Request a review** - Address feedback and wait for approval before merging.

### PR Guidelines

- Link the related issue with `Closes #issue-number`.
- Provide a clear description of what and why you changed.
- Define **Acceptance Criteria** with checkboxes:

  ```markdown
  ## Acceptance Criteria

  - [ ] Criterion 1
  - [ ] Criterion 2
  - [ ] Criterion 3
  ```

- Keep PRs focused on a single issue.
- Ensure all required CI checks pass.

### What are Acceptance Criteria?

Acceptance Criteria are clear, testable conditions that must be met for the PR to be considered complete. They help reviewers understand exactly what the PR accomplishes.

## Review Criteria

Every pull request must be reviewed before merging:

- **Into `dev`:** approval from at least one reviewer other than the author.
- **From `dev` into `main`:** review and approval by `nitrached`.

Reviewers must check the actual changes rather than relying on the PR author's claims:

- [ ] Every relevant point in the PR template is completed and verified (description, type of change, related issue, acceptance criteria).
- [ ] The implementation matches the PR description and all acceptance criteria.
- [ ] The branch solves one issue only, without unrelated changes.
- [ ] The code is readable and follows the project's conventions.
- [ ] Public Rust items have appropriate rustdoc documentation.
- [ ] Relevant tests and required CI checks pass.
- [ ] Documentation is updated where necessary.
- [ ] The reviewer has followed the verification guide on the PR branch and confirmed the expected results.

Request changes when any requirement is not met. The author must address blocking feedback before the PR is approved and merged.

These rules follow the [team organisation agreement](EIP/organisation/organisation-equipe.md) (in French).

## Code Guidelines

### Rust Style

- Follow the Rust naming conventions
- Use `cargo fmt` to format code automatically
- Run `cargo clippy` and fix all warnings
- Add documentation comments for public items

### Documentation

We use `cargo doc` (rustdoc) for function documentation. Please follow this format for all public items:

```rust
/// Brief description of what this function does.
///
/// More detailed explanation of the function's purpose and behavior,
/// if needed.
///
/// # Arguments
///
/// * `param1` - Description of the first parameter
/// * `param2` - Description of the second parameter
///
/// # Returns
///
/// Description of the return value
///
/// # Errors
///
/// Describes the cases where the function returns an error (if applicable, e.g. `Result`)
///
/// # Panics
///
/// Describes the cases where the function may panic (if applicable)
///
/// # Examples
///
/// ```
/// let result = my_function(value1, value2);
/// assert_eq!(result, expected);
/// ```
pub fn my_function(param1: Type, param2: Type) -> ReturnType {
    // implementation
}
```

### Notes on the format

- `@brief` -> simply the first line of the comment (rustdoc automatically treats the first sentence as the summary)
- `@param` -> `# Arguments` section with bullet points
- `@return` -> `# Returns` section
- `@note` -> can become `# Panics`, `# Errors`, or a free-form note depending on context
- `@example` -> `# Examples` section; code inside it is **automatically tested** by `cargo test` (doctest) - so prefer examples that actually compile and run
- The `# Arguments`, `# Returns`, etc. sections are a community convention (not enforced by the compiler), but this is the standard followed by the stdlib and most published crates

### Commit Messages

We follow the **Karma convention** for commit messages. This format ensures clear, semantic commits:

```
<type>(<scope>): <subject>

<body>

<footer>
```

**Type** (required):

- `feat` - A new feature
- `fix` - A bug fix
- `docs` - Documentation changes
- `style` - Code style changes (formatting, semicolons, etc.)
- `refactor` - Code refactoring without changing functionality
- `perf` - Performance improvements
- `test` - Adding or updating tests
- `chore` - Build process, dependencies, or tooling changes
- `ci` - CI/CD configuration changes

**Scope** (optional):

- Component or module name (e.g., `cli`, `parser`, `schema`, `transform`)

**Subject** (required):

- Use the imperative mood ("add" not "added")
- Use lowercase
- No period at the end
- Max 50 characters

**Body** (optional):

- Explain what and why, not how
- Wrap at 72 characters
- Separate from subject with a blank line

**Footer** (optional):

- Reference issues: `Closes #123`
- Breaking changes: `BREAKING CHANGE: description`

**Examples**:

```
feat(cli): add support for PostgreSQL schemas

Add PostgreSQL schema transformation support to the CLI.
This allows users to directly work with PostgreSQL-specific
schema features.

Closes #42
```

```
fix(parser): resolve recursive schema parsing error

The parser was not correctly handling deeply nested schemas.
This fix implements proper depth tracking.

Closes #156
BREAKING CHANGE: Schema.parse() now requires explicit depth limit
```

```
docs(readme): update installation instructions
```

## Reporting Issues

Found a bug? Here's how to report it:

1. **Check existing issues** - Avoid creating duplicates
2. **Create a new issue** - Click "New Issue" on GitHub
3. **Provide details**:
   - Clear title
   - Detailed description
   - Steps to reproduce
   - Expected vs actual behavior
   - Your environment (OS, Rust version, etc.)

For the complete process, see [Creating an Issue](#creating-an-issue).

## Security Issues

**Do not** open a public issue for security vulnerabilities. Please follow our [Security Policy](SECURITY.md) instead.

## License

By contributing to Transf-ORM-CLI, you agree that your contributions will be licensed under its license.

## Questions?

Feel free to:

- Open a discussion on GitHub
- Create an issue for clarification
- Check our wiki for documentation
