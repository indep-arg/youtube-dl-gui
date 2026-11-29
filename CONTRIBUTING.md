# Contributing to Open Video Downloader

Thanks for your interest in contributing!

Open Video Downloader (OVD) is a desktop app for downloading videos from the sites
[`yt-dlp`](https://github.com/yt-dlp/yt-dlp) supports. The backend is written in Rust with Tauri, and the
frontend in Vue 3 and TypeScript.

## Branching and workflow

We use a light Gitflow workflow:

- `main` is for active development, similar to a nightly build.
- `release` is the stable branch used for tagged releases.
- Other branches are named after their purpose, such as `feature/my-new-thing`, `bugfix/fixed-a-crash`
  or `chore/update-deps`.

When a release is ready, we bump the versions on `main` and merge it into `release`, which starts the
build and publishing pipeline.

## Commit style

We use Conventional Commits. Keep messages clear and add a scope when you can:

```text
feat(dispatcher): improve fairness algorithm
fix(header): handle invalid URL input gracefully
```

Avoid vague messages like "update stuff".

## Development setup

You need Node.js 24 or newer and the latest stable Rust.

Clone the repository, install the dependencies and run the app:

```sh
npm install
npm run tauri dev
```

## Code style

- Frontend: ESLint handles formatting and style. Run `npm run lint:fix` before committing.
- Backend: run `cargo fmt` and `cargo clippy` before pushing.
- Follow the style of the code around your change.

## Testing

- `npm run test:unit` runs the unit tests.
- `npm run test:e2e` runs the end-to-end tests (Playwright).
- `cargo test` runs the Rust tests.

New features and bug fixes should include tests for the common cases. Full coverage isn't required,
but tests should catch regressions.

## Pull requests

1. Target the `main` branch.
2. Make sure all CI checks pass (lint, build, tests).
3. Get at least one approval before merging.
4. Link related issues or milestones, if any.

Opening an issue before you start helps us track the work and lets others find related discussions.

## Translating

The steps, guidelines and checks for translations are in [docs/TRANSLATING.md](./docs/TRANSLATING.md).

## Need help?

If you're not sure where to start, open a draft PR or a discussion and we'll point you in the right
direction.

## License

By contributing, you agree that your code will be licensed under the same
[AGPL-3.0 license](./LICENSE) as the rest of the project.
