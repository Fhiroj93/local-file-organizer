# Contributing to Local File Organizer

Thank you for helping. The most useful contributions are file types, name patterns and platform fixes.

1. For anything larger than a small fix, open an issue first so we can agree on the approach.
2. Fork the repository, create a branch and run `npm install`.
3. Make the change. Add a test that fails without it.
4. Run `cargo test` and `npm run build:web`. Both must pass.
5. Open a pull request that says what changed and why. Add a screenshot for visible changes.

## Ground rules

- Keep people's data on their own device or server. Nothing may be sent elsewhere without a clear choice by the user.
- Write interface text in plain words. An error message says what happened and what to do next.
- Every control must work with a keyboard and on a phone.
- Add a dependency only when writing it ourselves would clearly be worse.

Be kind and assume good intentions. Harassment isn't accepted, and maintainers may remove comments or block accounts to stop it.
